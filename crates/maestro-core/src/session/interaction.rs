//! Turn vocabulary for interactive sessions.
//!
//! #948 retired the parallel `InteractionSession`/`InteractionState`
//! machine: the session lifecycle lives on the unified
//! [`super::types::Session`] (`SessionStatus::Interactive` +
//! `Session::settled_from`), the transcript on `Session::turns`, and the
//! deferred terminator on `ManagedSession::queued_terminator`. What
//! remains here is the turn vocabulary shared by the engine and the
//! Interaction screen.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Turn-level activity inside a kept-alive Interactive session (#948).
/// Drives the input lock while a follow-up streams. In-memory only —
/// distinct from `SessionStatus`, which models the session lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TurnState {
    #[default]
    Idle,
    Streaming,
}

/// Author of a single conversation turn. Named `TurnRole` to avoid
/// collision with `super::role::Role` (agent personality), which is a
/// distinct concept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnRole {
    User,
    Agent,
    System,
}

/// One conversational turn. `finished_at` is `None` while a turn streams.
/// `tools` and `cost_usd` (#1293) are `serde(default)` so state files
/// written before them still load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnRecord {
    pub role: TurnRole,
    pub content: String,
    pub started_at: DateTime<Utc>,
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    /// Tool calls the agent made during this turn, in order (#1293).
    #[serde(default)]
    pub tools: Vec<ToolCall>,
    /// What the provider reported for this turn on `Completed`. `None`
    /// while streaming, and when the provider reported no cost (#1293).
    #[serde(default)]
    pub cost_usd: Option<f64>,
}

/// One tool call inside an agent turn (#1293), from `StreamEvent::ToolUse`
/// and its `ToolResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    /// Command preview, file path or subagent name, when the stream gave one.
    #[serde(default)]
    pub arg: String,
    pub status: ToolStatus,
}

/// Where a tool call stands: no result yet, or the result's error flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Running,
    Ok,
    Err,
}

/// Human status line for a kept-alive Interactive session (#950): how the
/// underlying one-shot run settled, plus any linked PR. `None` until the
/// session settles (`settled_from` is `None`). Pure — shared by
/// [`super::types::Session::interactive_banner`] and the screen's view so the
/// text has one source.
pub fn settled_banner(
    settled_from: Option<super::types::SessionStatus>,
    pr_linked: Option<u64>,
) -> Option<String> {
    let status = settled_from?;
    let mut text = format!("Settled from {}", status.label());
    if status == super::types::SessionStatus::FailedGates {
        text.push_str(" — retry below");
    }
    if let Some(pr) = pr_linked {
        text.push_str(&format!(" · PR #{pr} linked"));
    }
    Some(text)
}

/// Streaming events consumed by the Interaction screen (#738) as a turn
/// runs. Since #947 these are derived from the pipeline session's
/// `StreamEvent`s (`App::forward_interactive_stream_event`); before that
/// they were emitted by the retired `interaction_turn` bare-spawn loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnEvent {
    TurnStarted { role: TurnRole, at: DateTime<Utc> },
    Chunk(String),
    TurnFinished { at: DateTime<Utc> },
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1293: state files written before `tools`, `cost_usd` and
    /// `Session::queued` existed must still load, with empty defaults.
    #[test]
    fn turn_record_serde_default() {
        let old = r#"{"role":"agent","content":"done","started_at":"2026-01-01T09:00:00Z","finished_at":"2026-01-01T09:00:30Z"}"#;
        let turn: TurnRecord = serde_json::from_str(old).expect("old turn loads");
        assert!(turn.tools.is_empty());
        assert_eq!(turn.cost_usd, None);
        assert_eq!(turn.content, "done");

        let session = super::super::types::Session::new(
            String::new(),
            "opus".into(),
            "orchestrator".into(),
            Some(7),
            None,
        );
        let mut value = serde_json::to_value(&session).expect("session serializes");
        let map = value.as_object_mut().expect("session is an object");
        map.remove("queued");
        map.insert(
            "turns".into(),
            serde_json::json!([serde_json::from_str::<serde_json::Value>(old).unwrap()]),
        );
        let loaded: super::super::types::Session =
            serde_json::from_value(value).expect("old session loads");
        assert_eq!(loaded.queued, None);
        assert_eq!(loaded.turns.len(), 1);
        assert!(loaded.turns[0].tools.is_empty());
    }
}
