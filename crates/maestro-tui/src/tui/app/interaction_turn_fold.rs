//! #1293 additions to the interactive pipeline, split from
//! `interaction_pipeline.rs` (file-size budget): tool calls on the chat
//! transcript (`StreamEvent::ToolUse` adds a running call to the streaming
//! agent turn, `ToolResult` settles the oldest running call of that tool,
//! or the oldest running call when the result names none),
//! and closing a turn on `Completed` with the cost the provider reported.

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
            // Results carry no tool-use id here, and Claude's carry no name
            // either (`"unknown"` / empty). Results come back in call order,
            // so settle the oldest running call of that name, else the
            // oldest running call.
            let running = |c: &&mut ToolCall| c.status == ToolStatus::Running;
            let same_name = turn
                .tools
                .iter()
                .any(|c| c.status == ToolStatus::Running && c.name == *tool);
            let call = (turn.tools.iter_mut())
                .filter(running)
                .find(|c| !same_name || c.name == *tool);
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

/// The cost `Completed` carried, as the provider reported it. `0` or a
/// non-finite value means "not reported" (`handle_event`'s rule too).
pub(super) fn reported_cost(cost_usd: f64) -> Option<f64> {
    (cost_usd.is_finite() && cost_usd > 0.0).then_some(cost_usd)
}

/// `Completed`: close the streaming agent turn with the reported cost and
/// unlock the composer (as before #1293).
pub(super) fn complete_turn(session: &mut Session, cost_usd: f64) -> DateTime<Utc> {
    let at = Utc::now();
    if let Some(turn) = streaming_agent_turn(&mut session.turns) {
        turn.finished_at = Some(at);
        turn.cost_usd = reported_cost(cost_usd);
    }
    session.turn_state = TurnState::Idle;
    at
}
