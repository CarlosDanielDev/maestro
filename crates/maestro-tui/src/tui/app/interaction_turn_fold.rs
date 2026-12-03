//! #1293 additions to the interactive pipeline, split from
//! `interaction_pipeline.rs` (file-size budget): tool calls on the chat
//! transcript (`StreamEvent::ToolUse` adds a running call to the streaming
//! agent turn, `ToolResult` settles the newest running call of that tool),
//! and sending the message queued mid-turn once the turn completes.

use super::App;
use super::interaction_pipeline::streaming_agent_turn;
use crate::session::interaction::{ToolCall, ToolStatus, TurnRecord};
use crate::session::types::StreamEvent;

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

impl App {
    /// Send the message typed during the turn that just completed, as the
    /// next turn of the same chat.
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
