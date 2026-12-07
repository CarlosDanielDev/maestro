//! `maestro sync-templates` in a freshly `maestro init`-ed project (#1683).
//!
//! These drive the real binary in a tempdir: the renderer reads
//! `.maestro/templates` and `.claude/skills` relative to the process cwd, so a
//! fresh project can only be exercised from its own working directory.

use std::path::Path;
use std::process::{Command, Output};

fn maestro(dir: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_maestro"))
        .args(args)
        .current_dir(dir)
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("NO_COLOR", "1")
        .output()
        .expect("spawn maestro")
}

/// `git init` + `maestro init --non-interactive`: one configured provider
/// (claude) and no `.claude/skills`, as a new user gets it.
fn fresh_project() -> (tempfile::TempDir, tempfile::TempDir) {
    let proj = tempfile::tempdir().expect("project tempdir");
    let home = tempfile::tempdir().expect("home tempdir");
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(proj.path())
        .output()
        .expect("spawn git init");
    assert!(git.status.success(), "git init failed");
    let init = maestro(proj.path(), home.path(), &["init", "--non-interactive"]);
    assert!(
        init.status.success(),
        "maestro init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    assert!(
        !proj.path().join(".claude/skills").exists(),
        "fixture assumption: a fresh init has no .claude/skills"
    );
    (proj, home)
}

fn enable_codex(proj: &Path) {
    let path = proj.join("maestro.toml");
    let mut toml = std::fs::read_to_string(&path).expect("read maestro.toml");
    toml.push_str("\n[agents.codex]\nkind = \"codex\"\n");
    std::fs::write(&path, toml).expect("write maestro.toml");
}

#[test]
fn sync_templates_dry_run_fresh_init_exits_0() {
    let (proj, home) = fresh_project();
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    assert!(
        out.status.success(),
        "dry-run must exit 0 in a fresh init; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn sync_templates_defaults_to_configured_providers() {
    let (proj, home) = fresh_project();
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "claude-only dry-run must pass");
    assert!(
        !stdout.contains("codex"),
        "codex is not in [agents]; it must not be planned:\n{stdout}"
    );

    // Enabling codex in [agents] puts it in the default selection, so the
    // same command now needs codex's skill files.
    enable_codex(proj.path());
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "codex enabled without skills must fail"
    );
    assert!(stderr.contains("`codex`"), "{stderr}");
}

#[test]
fn sync_templates_missing_skill_error_names_provider() {
    let (proj, home) = fresh_project();
    let out = maestro(
        proj.path(),
        home.path(),
        &["sync-templates", "--dry-run", "--provider", "codex"],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "missing skill must fail: {stderr}");
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 1, "error must be one line:\n{stderr}");
    let line = lines[0];
    assert!(line.contains("provider `codex`"), "names provider: {line}");
    assert!(
        line.contains("`.claude/skills/") && line.contains("/SKILL.md`"),
        "names the skill file path: {line}"
    );
    assert!(line.contains("hint:"), "carries a hint: {line}");
    assert_eq!(
        line.matches(".claude/skills/").count(),
        1,
        "path is not repeated: {line}"
    );
}

/// The single non-empty stderr line of a failed run.
fn one_error_line(out: &Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "run must fail: {stderr}");
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 1, "error must be one line:\n{stderr}");
    lines[0].to_string()
}

#[test]
fn sync_templates_reads_agents_from_dot_maestro_config() {
    let (proj, home) = fresh_project();
    enable_codex(proj.path());
    std::fs::rename(
        proj.path().join("maestro.toml"),
        proj.path().join(".maestro/config.toml"),
    )
    .expect("move config to .maestro/config.toml");
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let line = one_error_line(&out);
    assert!(
        line.contains("provider `codex`"),
        "codex enabled in .maestro/config.toml must be selected: {line}"
    );
}

#[test]
fn sync_templates_invalid_config_is_reported() {
    let (proj, home) = fresh_project();
    std::fs::write(proj.path().join("maestro.toml"), "[agents\nkind = 1\n")
        .expect("write broken maestro.toml");
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let line = one_error_line(&out);
    assert!(
        line.contains("maestro.toml"),
        "names the config file: {line}"
    );
    assert!(line.contains("expected"), "keeps the parse message: {line}");
}

#[test]
fn sync_templates_all_agents_disabled_is_reported() {
    let (proj, home) = fresh_project();
    let path = proj.path().join("maestro.toml");
    let toml = std::fs::read_to_string(&path).expect("read maestro.toml");
    let toml = toml.replacen(
        "[agents.claude]\nkind = \"claude\"\nenabled = true\n",
        "[agents.claude]\nkind = \"claude\"\nenabled = false\n",
        1,
    );
    assert!(toml.contains("enabled = false"), "fixture edit applied");
    std::fs::write(&path, toml).expect("write maestro.toml");
    // Not a silent empty render: the config itself is rejected.
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let line = one_error_line(&out);
    assert!(line.contains("disabled"), "says what is wrong: {line}");
}

#[test]
fn sync_templates_missing_skill_hint_names_agent_table() {
    let (proj, home) = fresh_project();
    let path = proj.path().join("maestro.toml");
    let mut toml = std::fs::read_to_string(&path).expect("read maestro.toml");
    toml.push_str("\n[agents.reviewer]\nkind = \"codex\"\n");
    std::fs::write(&path, toml).expect("write maestro.toml");
    let out = maestro(proj.path(), home.path(), &["sync-templates", "--dry-run"]);
    let line = one_error_line(&out);
    assert!(
        line.contains("[agents.reviewer]"),
        "hint names the table to disable: {line}"
    );
}
