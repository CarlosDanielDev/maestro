//! #1293 additions to the interactive pipeline, split from
//! `interaction_pipeline.rs` (file-size budget): tool calls on the chat
//! transcript (`StreamEvent::ToolUse` adds a running call to the streaming
//! agent turn, `ToolResult` settles the newest running call of that tool),
//! and sending the message queued mid-turn once the run has ended.

use super::App;
use super::interaction_pipeline::streaming_agent_turn;
use crate::session::interaction::{ToolCall, ToolStatus, TurnRecord, TurnState};
use crate::session::types::{Session, StreamEvent};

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

/// The provider run returned (`SESSION_RUN_ENDED_CODE`): the turn stops
/// streaming here, not on `Completed`, because only now is the conversation
/// id bound and the run no longer live. Returns the queued message to send
/// when the turn completed; a turn that failed (`Error` already set Idle)
/// or ended without `Completed` keeps its queue for the next send.
pub(super) fn end_run(session: &mut Session) -> Option<String> {
    if session.turn_state != TurnState::Streaming {
        return None;
    }
    session.turn_state = TurnState::Idle;
    match streaming_agent_turn(&mut session.turns) {
        Some(turn) => {
            turn.finished_at = Some(chrono::Utc::now());
            None
        }
        None => session.queued.take(),
    }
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
