pub mod claude;
pub mod claude_pricing;
pub mod codex;
pub mod minimax;
pub mod ollama;
pub mod openai_compat;
pub mod opencode;
pub mod parser;
pub mod quota;
pub mod qwen;
mod qwen_parser;
#[cfg(test)]
mod qwen_tests;
#[cfg(any(test, feature = "test-util"))]
pub mod test_fakes;
pub mod types;
#[cfg(test)]
mod types_tests;

/// Apply `[agents.<id>].env` to a command, skipping keys rejected by
/// [`crate::util::validate_agent_env_key`] (EXEC-4 / TRUST-2, #1029).
/// Config validation is the first line; this is the spawn-site backstop,
/// mirroring the plugin runner's re-validation.
pub(crate) fn apply_agent_env(
    cmd: &mut tokio::process::Command,
    env: &std::collections::BTreeMap<String, String>,
) {
    for (key, value) in env {
        if let Err(e) = crate::util::validate_agent_env_key(key) {
            tracing::warn!("Skipping unsafe env var {key}: {e}");
            continue;
        }
        cmd.env(key, value);
    }
}

/// Bind the conversation id as soon as the stream names it (#1665), not
/// when `run` returns: a lingering background child of the agent (#1139)
/// can hold stdout open long after the result line.
pub(crate) fn send_session_bound(
    events: &tokio::sync::mpsc::UnboundedSender<types::AgentProviderEvent>,
    id: &str,
) {
    let _ = events.send(types::AgentProviderEvent::Stream(
        crate::session::types::StreamEvent::Warning {
            code: crate::session::manager::SESSION_BOUND_CODE.to_string(),
            message: id.to_string(),
        },
    ));
}

/// Close a stream whose stdout ended without a result line (#1665): the
/// [`crate::session::manager::TURN_NO_RESULT_CODE`] marker, then the
/// synthetic `Completed { 0.0 }` the one-shot pipeline settles on. The
/// marker is how the interaction queue tells a crash from a real result.
pub(crate) fn send_no_result_completed(
    events: &tokio::sync::mpsc::UnboundedSender<types::AgentProviderEvent>,
) {
    use crate::session::types::StreamEvent;
    for event in [
        StreamEvent::Warning {
            code: crate::session::manager::TURN_NO_RESULT_CODE.to_string(),
            message: "stream ended without a result".to_string(),
        },
        StreamEvent::Completed { cost_usd: 0.0 },
    ] {
        let _ = events.send(types::AgentProviderEvent::Stream(event));
    }
}

#[allow(unused_imports)]
pub use claude::{ClaudeProvider, ClaudeTransport, InteractiveDriver};
#[allow(unused_imports)]
pub use codex::CodexProvider;
#[allow(unused_imports)]
pub use minimax::MinimaxProvider;
#[allow(unused_imports)]
pub use ollama::OllamaProvider;
#[allow(unused_imports)]
pub use opencode::OpenCodeProvider;
#[allow(unused_imports)]
pub use qwen::QwenProvider;
#[allow(unused_imports)]
pub use types::{
    AgentError, AgentHealthCheck, AgentOutputFormat, AgentProvider, AgentProviderDefinition,
    AgentProviderEvent, AgentProviderFactory, AgentProviderId, AgentProviderKind,
    AgentProvidersConfig, AgentRequest, AgentRunResult, AgentRunStarted, AgentTextOutput,
    ParserBinding,
};
