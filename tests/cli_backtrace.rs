//! Binary-level E2E for the #1699 CLI error rendering policy.
//!
//! Spawns the real `maestro` binary with `RUST_BACKTRACE=1` (issue #1699:
//! Rust devs often export it globally) and pins BOTH sides of the policy
//! through the real `main()` dispatch path:
//!
//! - a user-facing error (`trust` refusing non-interactively) prints its
//!   `Error:` message with NO anyhow `Stack backtrace`,
//! - a user error with a cause chain (malformed config) also prints no
//!   backtrace; `MAESTRO_BACKTRACE=1` brings the backtrace back.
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

/// A user error that carries a cause chain (malformed maestro.toml wraps the
/// toml error with `.with_context`) still prints one `Error:` line with its
/// causes and NO backtrace (#1699 Expected: "plus cause chain").
#[test]
fn cli_user_error_with_cause_chain_has_no_backtrace() {
    let home = hermetic_home();
    let dir = home.path().join("ws");
    fs::create_dir_all(&dir).unwrap();
    // Missing required `sessions` section → parse error wrapped with context.
    fs::write(
        dir.join("maestro.toml"),
        "[project]\nrepo = \"owner/repo\"\n",
    )
    .unwrap();

    let output = run_maestro(&dir, home.path(), &["trust"], &[]);

    assert!(!output.status.success(), "user error must exit non-zero");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Error: parsing ./maestro.toml"),
        "message must survive: {stderr}"
    );
    assert!(
        stderr.contains("sessions"),
        "the cause (missing `sessions`) must be printed: {stderr}"
    );
    assert!(
        !stderr.contains("Stack backtrace"),
        "user error with a cause chain must not print a backtrace: {stderr}"
    );
}

/// Internal errors keep a way to get their backtrace: `MAESTRO_BACKTRACE=1`
/// (on top of `RUST_BACKTRACE=1`) switches back to anyhow's full `Debug`
/// rendering. Panics are untouched (the panic hook is not changed).
#[test]
fn cli_internal_error_keeps_backtrace() {
    let home = hermetic_home();
    let dir = home.path().join("ws");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("maestro.toml"),
        "[project]\nrepo = \"owner/repo\"\n",
    )
    .unwrap();

    let output = run_maestro(&dir, home.path(), &["trust"], &[("MAESTRO_BACKTRACE", "1")]);

    assert!(!output.status.success(), "error must exit non-zero");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Stack backtrace"),
        "MAESTRO_BACKTRACE=1 must keep the backtrace: {stderr}"
    );
}
