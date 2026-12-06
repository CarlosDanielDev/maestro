//! Agent-command tests for the workspace trust gate (#1721).
//!
//! Kept apart from `trust_tests.rs` so both stay under the 400-LOC cap
//! (`docs/RUST-GUARDRAILS.md` §7). Loaded via `#[cfg(test)] #[path]`.

use super::*;
use crate::config::Config;

fn with_agent(kind: &str, command: &str) -> Config {
    let mut config: Config = toml::from_str(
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
    .unwrap();
    let command = toml::Value::String(command.to_string());
    let agent: crate::config::AgentConfig =
        toml::from_str(&format!("kind = \"{kind}\"\ncommand = {command}")).unwrap();
    config.agents.entries.insert("a".to_string(), agent);
    config
}

/// A built-in name padded with whitespace is a different PATH name, so it
/// must not pass as the built-in binary (#1721).
#[test]
fn trust_padded_builtin_agent_name_needs_trust() {
    for command in ["\u{3000}claude", "claude\u{00A0}", "claude ", " codex"] {
        let config = with_agent("claude", command);
        let keys: Vec<String> = inventory(&config).into_iter().map(|f| f.key).collect();
        assert_eq!(keys, vec!["agents.a.command"], "{command:?}");
        assert!(has_executable_agent_config(&config), "{command:?}");
    }
}

#[test]
fn trust_exact_builtin_agent_name_needs_no_trust() {
    for command in ["claude", "codex", "qwen", "opencode"] {
        let config = with_agent("claude", command);
        assert!(inventory(&config).is_empty(), "{command:?}");
        assert!(!has_executable_agent_config(&config), "{command:?}");
    }
}

/// Defense in depth: `AgentConfig::validate` already rejects these on load,
/// but the gate itself exempts only an exactly-empty command.
#[test]
fn trust_whitespace_only_agent_command_is_listed() {
    for command in ["\u{00A0}", "\u{3000}", " "] {
        let config = with_agent("claude", command);
        let keys: Vec<String> = inventory(&config).into_iter().map(|f| f.key).collect();
        assert_eq!(keys, vec!["agents.a.command"], "{command:?}");
        assert!(has_executable_agent_config(&config), "{command:?}");
    }
}
