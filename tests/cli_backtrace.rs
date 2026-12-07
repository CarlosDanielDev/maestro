//! Binary-level E2E for the #1699 CLI error rendering policy.
//!
//! Spawns the real `maestro` binary with `RUST_BACKTRACE=1` (issue #1699:
//! Rust devs often export it globally) and pins BOTH sides of the policy
//! through the real `main()` dispatch path:
//!
//! - a user-facing error (`trust` refusing non-interactively) prints its
//!   `Error:` message with NO anyhow `Stack backtrace`,
//! - an internal error (config parse failure, which carries a cause chain)
//!   keeps the backtrace.
//!
//! Offline, hermetic (isolated HOME). Unix only (mirrors `e2e_run_once.rs`).
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

fn run_maestro(
    dir: &Path,
    home: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_maestro"));
    cmd.args(args)
        .current_dir(dir)
        .env("RUST_BACKTRACE", "1")
        .env("NO_COLOR", "1")
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().expect("spawn maestro")
}

fn hermetic_home() -> TempDir {
    tempfile::tempdir().expect("temp home")
}

/// The trust refusal (#1045/#1699): non-interactive stdin on a config with an
/// executable command bails with the user-facing message.
#[test]
fn cli_user_error_has_no_backtrace_even_with_rust_backtrace() {
    let home = hermetic_home();
    let dir = home.path().join("ws");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("maestro.toml"),
        r#"[project]
repo = "owner/repo"

[sessions]

[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80

[notifications]

[agents]
default = "stub"

[agents.stub]
kind = "claude"
command = "./agent-stub"
"#,
    )
    .unwrap();

    let output = run_maestro(&dir, home.path(), &["trust"], &[]);

    assert!(!output.status.success(), "trust refusal must exit non-zero");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Refusing to trust non-interactively"),
        "user error message must survive: {stderr}"
    );
    assert!(
        !stderr.contains("Stack backtrace"),
        "user-facing error must not print a backtrace (RUST_BACKTRACE=1): {stderr}"
    );
}

/// Internal errors keep the backtrace. Driven through the real binary: a
/// config that fails to parse produces an anyhow error WITH a cause chain —
/// the shape a genuine internal failure produces — so `main()` must keep
/// rendering it with the backtrace under RUST_BACKTRACE=1.
#[test]
fn cli_internal_error_keeps_backtrace() {
    let home = hermetic_home();
    let dir = home.path().join("ws");
    fs::create_dir_all(&dir).unwrap();
    // Missing required `sessions` section → config parse error with a cause.
    fs::write(
        dir.join("maestro.toml"),
        "[project]\nrepo = \"owner/repo\"\n",
    )
    .unwrap();

    let output = run_maestro(&dir, home.path(), &["trust"], &[]);

    assert!(
        !output.status.success(),
        "internal error must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("parsing ./maestro.toml"),
        "internal error message must survive: {stderr}"
    );
    assert!(
        stderr.contains("Stack backtrace"),
        "internal error must keep the backtrace (RUST_BACKTRACE=1): {stderr}"
    );
}
