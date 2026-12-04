//! Turn send + telemetry for the Interaction screen (#738).
//!
//! Splits the send path and per-turn counters out of `mod.rs` (file-size
//! budget). Since #950 the transcript lives on the live `Session` (written by
//! the pipeline): `begin_turn` only returns the send action and bumps the
//! counters, and `log_turn_event` folds streaming `TurnEvent`s into the
//! activity-log line without touching turns.

use super::InteractionScreen;
use crate::session::interaction::TurnEvent;
use crate::session::interaction::TurnRole;
use crate::tui::ds::confirm::ConfirmOutcome;
use crate::tui::screens::ScreenAction;
use crossterm::event::KeyEvent;

impl InteractionScreen {
    /// Inject the global animation tick so the "agent responding" spinner
    /// advances each frame while streaming (#738 QA).
    pub fn set_spinner_context(&mut self, spinner_tick: usize) {
        self.spinner_tick = spinner_tick;
    }

    /// Record which provider/CLI and model the turns run against, shown in
    /// the screen header so the user knows who they are talking to (#738 QA).
    pub fn set_provider_context(
        &mut self,
        agent_label: impl Into<String>,
        model: impl Into<String>,
    ) {
        self.agent_label = agent_label.into();
        self.model = model.into();
    }

    /// Record the issue title shown in the header (#738 QA). Sanitized at this
    /// boundary so every downstream renderer (header + starter hint) is safe
    /// from terminal-escape injection in external GitHub titles.
    pub fn set_issue_title(&mut self, title: impl Into<String>) {
        self.issue_title = crate::tui::screens::sanitize_for_terminal(&title.into());
    }

    /// Seed the first turn from the launch-dialog prompt: push it as a `User`
    /// turn and flip to `Streaming` so the chat starts on the user's
    /// instruction. The dispatch enqueues the matching turn command (#738).
    pub fn seed_turn(&mut self, prompt: String) {
        let _ = self.begin_turn(prompt);
    }

    /// Current editor contents joined into one string. Seam for #738's
    /// submit; moved from `mod.rs` for the 400-line cap (#970).
    pub fn editor_text(&self) -> String {
        self.editor.text()
    }

    /// Reset the editor to an empty buffer (history untouched).
    pub(super) fn clear_editor(&mut self) {
        self.editor = super::input::new_editor();
    }

    /// The composer is out of reach: under the End chat dialog or the diff
    /// overlay, mid-teardown, or after the session ended. Paste is ignored
    /// then, and `focused_input` returns `None` so the ⌃K palette cannot
    /// act on it (#1657). A streaming turn does not block it (#1293).
    pub(super) fn composer_blocked(&self) -> bool {
        self.diff_review.is_some()
            || self.teardown_in_flight
            || self.end_confirm.is_some()
            || self.terminated
    }

    /// Bracketed paste (#970): into the composer only when typing would be
    /// accepted — never under an overlay or modal, mid-teardown, or after the
    /// session ended. Mid-turn it is accepted: the composer stays usable and
    /// `Enter` queues (#1293).
    pub(super) fn handle_paste(&mut self, event: &crossterm::event::Event) -> ScreenAction {
        if !self.composer_blocked() {
            self.editor.input(event.clone());
        }
        ScreenAction::None
    }

    /// Reset the per-turn chunk/timer counters and return the
    /// `SendInteractionTurn` action the dispatch turns into a spawned turn.
    /// The User turn + `Streaming` flip now happen on the live session in the
    /// pipeline (`dispatch_interaction_turn`, #947/#950) — the screen reads
    /// them back through the injected view, so it no longer pushes the turn.
    pub(super) fn begin_turn(&mut self, content: String) -> ScreenAction {
        // The last run is still live (its `Completed` came, the process did
        // not exit yet): a send joins the queue, never a second run (#1293).
        if self.view.run_live {
            if content.trim().is_empty() {
                return ScreenAction::None;
            }
            return ScreenAction::QueueInteractionTurn {
                issue_number: self.issue_number,
                prompt: content,
            };
        }
        self.stream_started_at = None;
        self.stream_chunks = 0;
        ScreenAction::SendInteractionTurn {
            issue_number: self.issue_number,
            prompt: content,
        }
    }

    /// `Enter` mid-turn (#1293): hand the draft to the session as the queued
    /// message. The pipeline sends it when the turn completes.
    pub(super) fn queue_input(&mut self) -> ScreenAction {
        let text = self.editor_text();
        if text.trim().is_empty() {
            return ScreenAction::None;
        }
        self.clear_editor();
        ScreenAction::QueueInteractionTurn {
            issue_number: self.issue_number,
            prompt: text,
        }
    }

    /// Route a key to the open End chat dialog (#1293). Only the typed
    /// issue number and `⏎` end the chat — the app terminates the session
    /// and starts the worktree wipe (#949); the screen terminates when the
    /// teardown result lands. `Esc` closes the dialog, not the screen.
    pub(super) fn handle_end_chat_key(&mut self, key: KeyEvent) -> ScreenAction {
        let Some(confirm) = self.end_confirm.as_mut() else {
            return ScreenAction::None;
        };
        match confirm.handle_key(key) {
            ConfirmOutcome::Pending => ScreenAction::None,
            ConfirmOutcome::Cancelled => {
                self.end_confirm = None;
                ScreenAction::None
            }
            ConfirmOutcome::Confirmed => {
                self.end_confirm = None;
                ScreenAction::QuitInteraction {
                    issue_number: self.issue_number,
                }
            }
        }
    }

    /// Fold one streaming [`TurnEvent`] into the screen's per-turn telemetry
    /// counters and emit the activity-log line (#950). The transcript itself
    /// lives on the live session (written by the pipeline) and is read back
    /// through the injected view — this method never mutates turns or
    /// lifecycle. `TurnFinished`/`Error` return the pinned activity-log line
    /// (#742); other events return [`ScreenAction::None`].
    pub fn log_turn_event(&mut self, event: &TurnEvent) -> ScreenAction {
        match event {
            TurnEvent::TurnStarted {
                role: TurnRole::Agent,
                at,
            } => {
                // Counted here, not on send: a queued message starts a turn
                // without a screen send (#1293).
                self.turn_count += 1;
                self.stream_started_at = Some(*at);
                self.stream_chunks = 0;
                ScreenAction::None
            }
            TurnEvent::TurnStarted { .. } => ScreenAction::None,
            TurnEvent::Chunk(_) => {
                self.stream_chunks += 1;
                ScreenAction::None
            }
            TurnEvent::TurnFinished { at } => {
                let ms = self
                    .stream_started_at
                    .map(|start| (*at - start).num_milliseconds().max(0))
                    .unwrap_or(0);
                super::activity_action(&crate::work::activity::InteractionActivity::TurnComplete {
                    issue: self.issue_number,
                    turn_index: self.turn_count,
                    chunk_count: self.stream_chunks,
                    duration_ms: ms,
                })
            }
            TurnEvent::Error(msg) => {
                // Every transition leaves exactly one log line (#742). The
                // System turn for the error is pushed onto the session by the
                // pipeline (`fail_interaction_turn`), not here.
                super::activity_action(&crate::work::activity::InteractionActivity::TurnFailed {
                    issue: self.issue_number,
                    detail: msg.clone(),
                })
            }
        }
    }
}
