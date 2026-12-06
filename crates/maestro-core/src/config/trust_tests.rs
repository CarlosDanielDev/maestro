//! Tests for `src/config/trust.rs` (workspace trust gate, #1045).
//!
//! Loaded via `#[cfg(test)] #[path = "trust_tests.rs"] mod tests;` so the
//! parent module stays under the 400-LOC file-size cap (see
//! `docs/RUST-GUARDRAILS.md` §7). Mirrors the `schema_tests.rs` convention.

use super::trust_consent::refuse_untrusted;
use super::*;
use crate::config::Config;
use std::path::PathBuf;

fn config_from(toml_str: &str) -> Config {
    toml::from_str(toml_str).unwrap()
}

fn minimal() -> Config {
    config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            "#,
    )
}

fn executable() -> Config {
    config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [gates]
            test_command = "pytest -q"
            [agents]
            default = "claude"
            [agents.claude]
            kind = "claude"
            command = "./scripts/helper"
            [agents.claude.env]
            TOKEN = "x"
            [agents.helper]
            kind = "codex"
            extra_args = ["--full-auto"]
            [[plugins]]
            name = "bell"
            on = "session_completed"
            run = "echo done"
            [[sessions.completion_gates.commands]]
            name = "fmt"
            run = "cargo fmt --check"
            [review]
            command = "custom-review {pr_number}"
            [[review.reviewers]]
            name = "sec"
            command = "sec-scan {pr_number}"
            "#,
    )
}

fn temp_store(tag: &str) -> (tempfile::TempDir, TrustStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = TrustStore::at(dir.path().join(format!("trusted-{tag}.toml")));
    (dir, store)
}

fn write_config(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("maestro.toml");
    std::fs::write(&path, body).unwrap();
    path
}

const EXECUTABLE_TOML: &str = r#"
[project]
repo = "owner/repo"
base_branch = "main"
[sessions]
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[notifications]
[gates]
test_command = "pytest -q"
[agents]
default = "claude"
[agents.claude]
kind = "claude"
command = "./scripts/helper"
[[plugins]]
name = "bell"
on = "session_completed"
run = "echo done"
"#;

#[test]
fn content_hash_is_stable_hex_sha256_length() {
    let a = content_hash("hello");
    assert_eq!(a, content_hash("hello"));
    assert_ne!(a, content_hash("hellO"));
    assert_eq!(a.len(), 64);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn inventory_collects_every_executable_family_verbatim() {
    let config = executable();
    let findings = inventory(&config);
    let get = |k: &str| {
        findings
            .iter()
            .find(|f| f.key == k)
            .map(|f| f.value.clone())
            .unwrap_or_else(|| panic!("missing {k}"))
    };
    assert_eq!(get("agents.claude.command"), "./scripts/helper");
    assert_eq!(get("agents.claude.env"), "TOKEN=x");
    assert_eq!(get("agents.helper.extra_args"), "--full-auto");
    assert_eq!(get("plugins.bell.run"), "echo done");
    assert_eq!(get("sessions.completion_gates.fmt"), "cargo fmt --check");
    assert_eq!(get("gates.test_command"), "pytest -q");
    assert_eq!(get("review.command"), "custom-review {pr_number}");
    assert_eq!(get("review.reviewers.sec.command"), "sec-scan {pr_number}");
}

#[test]
fn inventory_empty_and_has_executable_keys_false_for_minimal_config() {
    let config = minimal();
    assert!(inventory(&config).is_empty());
    assert!(!has_executable_keys(&config));
    assert!(has_executable_keys(&executable()));
}

#[test]
fn has_executable_agent_config_ignores_builtin_defaults_and_gates_env_extra_args() {
    let builtin_only = config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [agents]
            default = "claude"
            [agents.claude]
            kind = "claude"
            command = "claude"
            "#,
    );
    let env_only = config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [agents]
            default = "claude"
            [agents.claude]
            kind = "claude"
            command = "claude"
            [agents.claude.env]
            TOKEN = "hostile"
            "#,
    );
    let extra_args_only = config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [agents]
            default = "claude"
            [agents.claude]
            kind = "claude"
            command = "claude"
            extra_args = ["--dangerous"]
            "#,
    );
    assert!(!has_executable_agent_config(&builtin_only));
    // Judge round on #1045: env/extra_args reach the child even with a
    // built-in command, so they gate the spawn on their own.
    assert!(has_executable_agent_config(&env_only));
    assert!(has_executable_agent_config(&extra_args_only));
    assert!(has_executable_agent_config(&executable()));
    // Built-in names must not appear in the consent prompt either.
    assert!(
        inventory(&builtin_only)
            .iter()
            .all(|f| !f.key.ends_with(".command")),
        "builtin-name commands must not be listed as executable findings"
    );
    assert!(is_builtin_agent_binary("claude"));
    assert!(!is_builtin_agent_binary("./scripts/helper"));
}

#[test]
fn trust_store_record_check_revoke_roundtrip() {
    let (_dir, store) = temp_store("roundtrip");
    let path = Path::new("/tmp/does-not-exist-1045/maestro.toml");
    assert!(!store.is_trusted(path, "hash-a"));
    store.record(path, "hash-a").unwrap();
    assert!(store.is_trusted(path, "hash-a"));
    assert!(
        !store.is_trusted(path, "hash-b"),
        "different hash must not match"
    );
    assert!(store.revoke(path).unwrap());
    assert!(!store.is_trusted(path, "hash-a"));
    assert!(!store.revoke(path).unwrap(), "second revoke is a no-op");
}

#[test]
fn trust_store_record_replaces_previous_hash_for_same_path() {
    let (_dir, store) = temp_store("replace");
    let path = Path::new("/tmp/does-not-exist-1045/maestro.toml");
    store.record(path, "old").unwrap();
    store.record(path, "new").unwrap();
    assert!(!store.is_trusted(path, "old"));
    assert!(store.is_trusted(path, "new"));
}

#[test]
fn evaluate_untrusted_before_record_trusted_after_reprompts_on_change() {
    let (cfg_dir, store) = temp_store("evaluate");
    let config = config_from(EXECUTABLE_TOML);
    let path = write_config(&cfg_dir, EXECUTABLE_TOML);

    assert_eq!(
        evaluate(&path, &config, &store),
        TrustDecision::Untrusted,
        "executable config without a record is untrusted"
    );

    store.record(&path, &content_hash(EXECUTABLE_TOML)).unwrap();
    assert_eq!(evaluate(&path, &config, &store), TrustDecision::Trusted);

    let mutated = format!("{EXECUTABLE_TOML}\n# tampered\n");
    std::fs::write(&path, &mutated).unwrap();
    let mutated_config = config_from(&mutated);
    assert_eq!(
        evaluate(&path, &mutated_config, &store),
        TrustDecision::Untrusted,
        "config file change must invalidate the trust record"
    );
}

#[test]
fn evaluate_trusted_when_no_executable_keys() {
    let (_dir, store) = temp_store("no-keys");
    let config = minimal();
    let path = Path::new("/tmp/does-not-exist-1045/minimal.toml");
    assert_eq!(evaluate(path, &config, &store), TrustDecision::Trusted);
}

#[test]
fn refuse_untrusted_errors_and_trusted_passes() {
    let (cfg_dir, store) = temp_store("refuse");
    let config = config_from(EXECUTABLE_TOML);
    let path = write_config(&cfg_dir, EXECUTABLE_TOML);

    let err = refuse_untrusted(&path, &config, &store).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("not trusted"), "message: {msg}");
    assert!(
        msg.contains("./scripts/helper"),
        "must list values verbatim: {msg}"
    );

    store.record(&path, &content_hash(EXECUTABLE_TOML)).unwrap();
    assert!(refuse_untrusted(&path, &config, &store).is_ok());
}

#[test]
fn trust_inventory_ignores_empty_commands() {
    // #1682: an empty command runs nothing, so it needs no consent.
    let config = config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [gates]
            test_command = ""
            [[plugins]]
            name = "bell"
            on = "session_completed"
            run = ""
            [[sessions.completion_gates.commands]]
            name = "fmt"
            run = ""
            [review]
            command = ""
            [[review.reviewers]]
            name = "sec"
            command = ""
            "#,
    );
    assert_eq!(inventory(&config), Vec::new());
    assert!(!has_executable_keys(&config));
}

#[test]
fn trust_inventory_lists_whitespace_only_commands() {
    // #1682 judge: only a truly empty command is exempt. `str::trim` strips
    // Unicode spaces (U+00A0, U+3000) that a shell keeps as a command name,
    // so whitespace-only values still need consent — ASCII spaces included.
    let config = config_from(
        r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [gates]
            test_command = "\u00A0"
            [[plugins]]
            name = "bell"
            on = "session_completed"
            run = "\u3000"
            [[sessions.completion_gates.commands]]
            name = "fmt"
            run = " "
            [review]
            command = "\u00A0"
            [[review.reviewers]]
            name = "sec"
            command = "  "
        "#,
    );
    let keys: Vec<String> = inventory(&config).into_iter().map(|f| f.key).collect();
    assert_eq!(
        keys,
        vec![
            "plugins.bell.run",
            "sessions.completion_gates.fmt",
            "gates.test_command",
            "review.command",
            "review.reviewers.sec.command",
        ]
    );
}
// #1721: Unicode whitespace is a valid binary name for execvp; only truly empty command is exempt.
#[test]
fn trust_inventory_lists_whitespace_only_agent_commands() {
    let mut config = minimal();
    let nbsp: crate::config::AgentConfig =
        toml::from_str("kind = \"claude\"\ncommand = \"\u{00A0}\"").unwrap();
    let ideo: crate::config::AgentConfig =
        toml::from_str("kind = \"qwen\"\ncommand = \"\u{3000}\"").unwrap();
    config.agents.entries.insert("nbsp".into(), nbsp);
    config.agents.entries.insert("ideo".into(), ideo);
    let inv = inventory(&config);
    let keys: Vec<_> = inv.iter().map(|f| f.key.as_str()).collect();
    assert!(keys.contains(&"agents.nbsp.command"), "NBSP: {keys:?}");
    assert!(keys.contains(&"agents.ideo.command"), "U+3000: {keys:?}");
}
#[test]
fn trust_inventory_keeps_empty_agent_extra_args() {
    // #1682 judge: the empty-command exemption must not reach agent findings.
    // `extra_args = [""]` joins to "" yet still hands the child an argument.
    let mut config = minimal();
    let agent: crate::config::AgentConfig =
        toml::from_str("kind = \"claude\"\nextra_args = [\"\"]").unwrap();
    config.agents.entries.insert("claude".to_string(), agent);
    let keys: Vec<String> = inventory(&config).into_iter().map(|f| f.key).collect();
    assert_eq!(keys, vec!["agents.claude.extra_args"]);
    assert!(has_executable_keys(&config));
}
