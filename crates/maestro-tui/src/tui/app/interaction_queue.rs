//! Interaction queue send (#1665): the one message typed mid-turn waits on
//! the screen and goes out at the first safe turn boundary.

use super::App;
use crate::session::interaction::TurnState;

impl App {
    /// Send the waiting message for `issue_number` once it is safe: the turn
    /// is idle, ended on a real result line (`turn_result == Some(true)`, so
    /// never after a crash's synthetic `Completed`), and the conversation id
    /// is bound (so a first-turn queue never opens a new, empty
    /// conversation). It does not wait for `run` to return: a lingering
    /// background child (#1139) would hold it forever. Called after every
    /// interactive stream event; the id bind and the result can land in
    /// either order. The take makes it a one-shot.
    pub(crate) fn flush_interaction_queue(&mut self, issue_number: u64) {
        let ready = self
            .pool
            .interactive_managed(issue_number)
            .is_some_and(|managed| {
                managed.session.turn_state == TurnState::Idle
                    && managed.turn_result == Some(true)
                    && managed.session.agent_session_id.is_some()
            });
        if !ready {
            return;
        }
        let Some(prompt) = (self.screen_state.interaction_screen.as_mut())
            .filter(|screen| screen.is_for_issue(issue_number))
            .and_then(|screen| screen.take_queued())
        else {
            return;
        };
        self.pending_commands
            .push(super::TuiCommand::SendInteractionTurn {
                issue_number,
                prompt,
                model: self.session_config.default_model.clone(),
            });
    }
}
