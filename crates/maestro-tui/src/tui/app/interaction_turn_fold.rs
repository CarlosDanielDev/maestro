//! #1293 additions to the interactive pipeline, split from
//! `interaction_pipeline.rs` (file-size budget): tool calls on the chat
//! transcript (`StreamEvent::ToolUse` adds a running call to the streaming
//! agent turn, `ToolResult` settles the newest running call of that tool),
//! and sending the message queued mid-turn once the run has ended.

use super::App;
use super::interaction_pipeline::streaming_agent_turn;
use crate::session::interaction::{ToolCall, ToolStatus, TurnRecord, TurnState};
use crate::session::types::{Session, StreamEvent};
use chrono::{DateTime, Utc};

/// Fold one tool event into the in-flight agent turn. Other events, and
/// tool events with no streaming turn, change nothing.
pub(super) fn fold_tool_event(turns: &mut [TurnRecord], event: &StreamEvent) {
    let Some(turn) = streaming_agent_turn(turns) else {
        return;
    };
    match event {
        StreamEvent::ToolUse {
            tool,
            file_path,
            command_preview,
            subagent_name,
        } => {
            let arg = (command_preview.as_ref())
                .or(file_path.as_ref())
                .or(subagent_name.as_ref())
                .cloned()
                .unwrap_or_default();
            turn.tools.push(ToolCall {
                name: tool.clone(),
                arg,
                status: ToolStatus::Running,
            });
        }
        StreamEvent::ToolResult { tool, is_error } => {
            let call = (turn.tools.iter_mut().rev())
                .find(|c| c.status == ToolStatus::Running && c.name == *tool);
            if let Some(call) = call {
                call.status = if *is_error {
                    ToolStatus::Err
                } else {
                    ToolStatus::Ok
                };
            }
        }
        _ => {}
    }
}

/// The cost `Completed` carried, as the provider reported it (#1293). `0`
/// or a non-finite value means "not reported" (`handle_event`'s rule too).
pub(super) fn reported_cost(cost_usd: f64) -> Option<f64> {
    (cost_usd.is_finite() && cost_usd > 0.0).then_some(cost_usd)
}

/// A chat turn is dispatched: it streams, and its provider run is live
/// until `SESSION_RUN_ENDED_CODE` arrives.
pub(super) fn start_run(session: &mut Session) {
    session.turn_state = TurnState::Streaming;
    session.run_live = true;
    session.run_completed = false;
}

/// `Completed`: the turn is done and the screen is free (Idle), even when
/// the run lingers (a background child, #1139). The queued message waits
/// for the run to end ([`end_run`]); a stderr `Error` around `Completed`
/// does not undo `run_completed`.
pub(super) fn complete_turn(session: &mut Session, cost_usd: f64) -> DateTime<Utc> {
    let at = Utc::now();
    if let Some(turn) = streaming_agent_turn(&mut session.turns) {
        turn.finished_at = Some(at);
        turn.cost_usd = reported_cost(cost_usd);
    }
    session.turn_state = TurnState::Idle;
    session.run_completed = true;
    at
}

/// The provider run returned (`SESSION_RUN_ENDED_CODE`, sent after the
/// conversation id is bound). Returns the queued message to send when the
/// run completed; a run that ended without `Completed` keeps its queue for
/// the next send (and settles a turn still streaming).
pub(super) fn end_run(session: &mut Session) -> Option<String> {
    session.run_live = false;
    if let Some(turn) = streaming_agent_turn(&mut session.turns) {
        turn.finished_at = Some(Utc::now());
    }
    session.turn_state = TurnState::Idle;
    std::mem::take(&mut session.run_completed)
        .then(|| session.queued.take())
        .flatten()
}

impl App {
    /// Send the message typed during the turn whose run just ended, as the
    /// next turn of the same chat (it resumes the bound conversation).
    pub(super) fn send_queued_turn(&mut self, issue_number: u64, prompt: String) {
        let model = self.session_config.default_model.clone();
        self.pending_commands
            .push(super::TuiCommand::SendInteractionTurn {
                issue_number,
                prompt,
                model,
            });
    }
}
