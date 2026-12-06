//! Doctor side of #1721: an untrusted config whose agent command is a
//! built-in name padded with whitespace must not be probed (executed).
//! Loaded via `#[cfg(test)] #[path]` so `doctor.rs` does not grow.

use super::*;
use crate::config::trust::TrustDecision;
use crate::config::{AgentConfig, ResolvedAgentConfig};

#[test]
fn doctor_untrusted_padded_builtin_command_is_not_probed() {
    for command in ["\u{3000}claude", "claude\u{00A0}", "claude "] {
        let value = toml::Value::String(command.to_string());
        let config: AgentConfig =
            toml::from_str(&format!("kind = \"claude\"\ncommand = {value}")).unwrap();
        let resolved = ResolvedAgentConfig {
            id: "claude".to_string(),
            config,
        };
        let result = check_resolved_agent_runtime_with_trust(
            resolved,
            CheckSeverity::Optional,
            TrustDecision::Untrusted,
        );
        assert!(
            result.message.contains("not probed"),
            "{command:?} was probed: {}",
            result.message
        );
    }
}
