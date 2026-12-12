//! Binary-level E2E: `maestro run --once` against a stub agent.
//!
//! Spawns the real binary in a temp dir with a stub agent script. Offline:
//! `--prompt` + `--skip-doctor`, no `gh`, no network. Unix only (the stub is a shell script).
#![cfg(unix)]

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

const STUB_SESSION_ID: &str = "e2e00000-0000-0000-0000-000000000001";
const RUN_TIMEOUT: Duration = Duration::from_secs(60);
/// #1412: a refused run never reaches the agent, so it must end in seconds.
const ERRORED_RUN_TIMEOUT: Duration = Duration::from_secs(15);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

fn install_stub(dir: &Path) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e2e_stub_agent.sh");
    let dst = dir.join("stub-agent.sh");
    fs::copy(&src, &dst).expect("copy stub agent fixture");
    fs::set_permissions(&dst, fs::Permissions::from_mode(0o755)).expect("chmod stub agent");
    dst
}

fn write_config(dir: &Path, stub: &Path, permission_mode: &str) {
    // Escape the path as a TOML string; a bare `format!` breaks on quotes or backslashes.
    let command = toml::Value::String(stub.display().to_string()).to_string();
    let toml = format!(
        r#"[project]
repo = "owner/repo"

# Headless Claude refuses to start with no permission mode and no allowed
# tools (#1395).
[sessions]
permission_mode = "{permission_mode}"

[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80

[github]

[notifications]

[gates]
enabled = false

[agents]
default = "stub"

[agents.stub]
kind = "claude"
command = {command}
"#
    );
    fs::write(dir.join("maestro.toml"), toml).expect("write maestro.toml");
}

/// Workspace trust gate (#1045): the fixture config declares a stub
/// `command`, so the workspace must be trusted before `maestro run` will
/// execute it. Runs `maestro trust --yes` with the same hermetic HOME so
/// the record lands where the run below reads it.
fn trust_workspace(dir: &Path, home: &Path) {
    let output = Command::new(env!("CARGO_BIN_EXE_maestro"))
        .args(["trust", "--yes"])
        .current_dir(dir)
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .output()
        .expect("spawn maestro trust");
    assert!(
        output.status.success(),
        "maestro trust failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// #1848: sessions run only in a worktree, so the work dir is a git repo
/// with one commit.
fn git_init(dir: &Path) {
    for args in [
        &["init", "-q", "-b", "main"][..],
        &[
            "-c",
            "user.email=e2e@example.com",
            "-c",
            "user.name=e2e",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    ] {
        let ok = Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git on PATH");
        assert!(ok.success(), "git {args:?}");
    }
}

/// Runs `maestro run --prompt hello --once --skip-doctor` in `dir`, killing it after `timeout`.
///
/// Hermetic: HOME and XDG dirs point under `home`, and inherited `MAESTRO_*` vars are removed,
/// so the developer shell cannot leak in. PATH is inherited, but the stub is referenced by
/// absolute path, so a real `claude` on PATH is never used.
///
/// On timeout only maestro is killed, not an agent it spawned. stdout/stderr are files,
/// not pipes, so `cargo test` cannot hang on a full pipe.
fn run_maestro_once(dir: &Path, home: &Path, timeout: Duration) -> ExitStatus {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_maestro"));
    cmd.args(["run", "--prompt", "hello", "--once", "--skip-doctor"])
        .current_dir(dir)
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .stdin(Stdio::null())
        .stdout(File::create(dir.join("stdout.txt")).expect("create stdout.txt"))
        .stderr(File::create(dir.join("stderr.txt")).expect("create stderr.txt"));
    for (key, _) in std::env::vars().filter(|(k, _)| k.starts_with("MAESTRO_")) {
        cmd.env_remove(key);
    }
    let mut child = cmd.spawn().expect("spawn maestro binary");

    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().expect("poll maestro child") {
            return status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "maestro run --once exceeded {timeout:?}; see {}",
                dir.display()
            );
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn read_or_empty(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Finds a completed session bound to the stub's agent session id.
/// The app may create a second record (hollow-completion retry), so this
/// accepts any match rather than requiring exactly one session.
fn find_completed_stub_session(dir: &Path) -> serde_json::Value {
    let state_path = dir.join("maestro-state.json");
    let state_text = fs::read_to_string(&state_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", state_path.display()));
    let state: serde_json::Value =
        serde_json::from_str(&state_text).expect("maestro-state.json is valid JSON");
    let sessions = state["sessions"]
        .as_array()
        .expect("state has sessions array");

    sessions
        .iter()
        .find(|s| s["status"] == "completed" && s["agent_session_id"] == STUB_SESSION_ID)
        .cloned()
        .unwrap_or_else(|| {
            panic!("no completed session with agent_session_id {STUB_SESSION_ID}:\n{state_text}")
        })
}

/// Success path only. The app marks a session `completed` even when the stub exits nonzero,
/// emits `error_during_execution`, or omits the result line (checked by mutation). So `status`
/// alone is weak. The real assertions are `agent_session_id == STUB_SESSION_ID` (which fails
/// when the agent never reported) and the `ASSISTANT: stub reply` log line.
#[test]
fn run_once_completes_offline_against_stub_agent() {
    let work = TempDir::new().expect("temp work dir");
    git_init(work.path());
    let home = TempDir::new().expect("temp home dir");
    let stub = install_stub(work.path());
    write_config(work.path(), &stub, "acceptEdits");
    trust_workspace(work.path(), home.path());

    let status = run_maestro_once(work.path(), home.path(), RUN_TIMEOUT);
    let stdout = read_or_empty(&work.path().join("stdout.txt"));
    let stderr = read_or_empty(&work.path().join("stderr.txt"));
    assert!(
        status.success(),
        "maestro exited {status}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
    );

    let session = find_completed_stub_session(work.path());
    let session_id = session["id"].as_str().expect("session has id");

    let log_path = work
        .path()
        .join(".maestro/logs")
        .join(format!("{session_id}.log"));
    let log = read_or_empty(&log_path);
    assert!(
        log.contains("ASSISTANT: stub reply"),
        "{} has no `ASSISTANT: stub reply` line:\n{log}",
        log_path.display()
    );
}

/// #1412: the headless guard refuses `permission_mode = "default"` with no
/// allowed tools, and that error is never retried. `--once` used to hang
/// here; it must exit non-zero and show the error. `ERRORED_RUN_TIMEOUT` guards it.
#[test]
fn run_once_exits_nonzero_with_error_when_last_attempt_errors() {
    let work = TempDir::new().expect("temp work dir");
    git_init(work.path());
    let home = TempDir::new().expect("temp home dir");
    let stub = install_stub(work.path());
    write_config(work.path(), &stub, "default");
    trust_workspace(work.path(), home.path());

    let status = run_maestro_once(work.path(), home.path(), ERRORED_RUN_TIMEOUT);
    let stdout = read_or_empty(&work.path().join("stdout.txt"));
    let stderr = read_or_empty(&work.path().join("stderr.txt"));
    let report = format!("exit {status}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}");
    assert!(!status.success(), "an errored run must fail: {report}");
    assert!(
        stderr.contains("Headless Claude cannot ask for permissions"),
        "stderr must name the session's error: {report}"
    );
}

/// #1848: when no worktree can be made (here: not a git repo), the run
/// fails before the agent starts, says why on stderr, and
/// never runs the agent in the project root.
#[test]
fn run_once_fails_before_spawn_when_no_worktree_can_be_made() {
    let work = TempDir::new().expect("temp work dir");
    let home = TempDir::new().expect("temp home dir");
    // An agent that only records that it was started.
    let stub = work.path().join("spawn-probe.sh");
    fs::write(&stub, "#!/bin/sh\ntouch \"$0.ran\"\n").expect("write probe");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod probe");
    write_config(work.path(), &stub, "acceptEdits");
    trust_workspace(work.path(), home.path());

    let status = run_maestro_once(work.path(), home.path(), ERRORED_RUN_TIMEOUT);
    let stderr = read_or_empty(&work.path().join("stderr.txt"));
    assert!(!status.success(), "exit {status}\n{stderr}");
    assert!(stderr.contains("Worktree failed"), "{stderr}");
    assert!(
        stderr.contains("run this inside a git repository"),
        "{stderr}"
    );
    assert!(
        !work.path().join("spawn-probe.sh.ran").exists(),
        "zero spawns"
    );
}
