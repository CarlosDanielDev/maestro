//! #1845: `maestro doctor` row that lists the allowed-tool rules a headless
//! session derives from `maestro.toml` ([`crate::session::gate_tools`]).

use super::{CheckResult, CheckSeverity};
use crate::config::Config;
use crate::config::trust::TrustDecision;

pub(super) const ROW: &str = "headless tools";

/// The derived rules, or why there are none. Informational: never fails.
pub(super) fn check(config: &Config, trust: TrustDecision) -> CheckResult {
    let message = match trust {
        TrustDecision::Untrusted => "none: workspace not trusted".to_string(),
        TrustDecision::Trusted => {
            crate::session::gate_tools::derived_allowed_tools(config, trust).join(", ")
        }
    };
    CheckResult::pass(ROW, message, CheckSeverity::Optional)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[project]
repo = "owner/repo"
test_command = "cargo test"
[sessions]
[[sessions.completion_gates.commands]]
name = "fmt"
run = "cargo fmt -- --check"
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[github]
[notifications]
slack_webhook_url = ""
"#;

    fn row(trust: TrustDecision) -> CheckResult {
        let cfg: Config = toml::from_str(TOML).expect("test config parses");
        super::super::config_dependent_checks(Some(&cfg), false, Some("no-such-agent"), trust)
            .into_iter()
            .find(|c| c.name == ROW)
            .expect("doctor has a headless tools row")
    }

    #[test]
    fn doctor_lists_derived_allowed_commands() {
        let row = row(TrustDecision::Trusted);
        assert!(row.passed);
        for want in [
            "Bash(cargo fmt -- --check)",
            "Bash(cargo test)",
            "Bash(git status)",
        ] {
            assert!(row.message.contains(want), "{want}: {}", row.message);
        }
    }

    #[test]
    fn doctor_lists_no_commands_for_an_untrusted_workspace() {
        let row = row(TrustDecision::Untrusted);
        assert_eq!(row.message, "none: workspace not trusted");
    }
}
