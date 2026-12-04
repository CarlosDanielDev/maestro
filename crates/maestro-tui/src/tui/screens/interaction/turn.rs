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

/// In-screen note when `Ctrl+P` is pressed mid-turn (#1665).
const PUSHUP_REFUSED: &str = "Ctrl+P waits for the turn to end";

/// The one message typed mid-turn and the note for a refused key (#1665).
/// Screen-local: the app takes the queue at a safe turn boundary
/// (`App::flush_interaction_queue`); a failed turn leaves it here.
#[derive(Debug, Default)]
pub(super) struct Pending {
    queued: Option<String>,
    note: Option<&'static str>,
}

/// `queued` then `text`, one per line; either may be missing.
fn join(queued: Option<String>, text: String) -> String {
    match queued {
        Some(q) if !text.trim().is_empty() => format!("{q}\n{text}"),
        Some(q) => q,
        None => text,
    }
}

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
    /// then, and `focused_input` returns `None` so the ⌃K palette cannot act
    /// on it (#1657). A streaming turn no longer blocks it (#1665).
    pub(super) fn composer_blocked(&self) -> bool {
        self.diff_review.is_some()
            || self.teardown_in_flight
            || self.end_confirm.is_some()
            || self.terminated
    }

    /// `⏎` on an idle composer: send the editor text. A queue kept after a
    /// failed turn (#1665) goes with it, first, so it is never lost.
    pub(super) fn send_input(&mut self) -> ScreenAction {
        let text = self.editor_text();
        let queued = self.pending.queued.take();
        if queued.is_none() && text.trim().is_empty() {
            return ScreenAction::None;
        }
        self.clear_editor();
        self.begin_turn(join(queued, text))
    }

    /// `⏎` mid-turn (#1665): the editor text becomes the one waiting
    /// message; a second `⏎` appends to it. Nothing is sent here.
    pub(super) fn queue_input(&mut self) -> ScreenAction {
        let text = self.editor_text();
        if !text.trim().is_empty() {
            self.clear_editor();
            self.pending.queued = Some(join(self.pending.queued.take(), text));
        }
        ScreenAction::None
    }

    /// `Ctrl+P` mid-turn (#1665): never queued, said on screen instead.
    pub(super) fn refuse_pushup(&mut self) -> ScreenAction {
        self.pending.note = Some(PUSHUP_REFUSED);
        ScreenAction::None
    }

    /// Take the waiting message for sending (#1665). The app calls it only
    /// once the turn has a real result and the conversation id is bound.
    pub(crate) fn take_queued(&mut self) -> Option<String> {
        self.pending.queued.take()
    }

    /// Input title notes: `QUEUED` while a message waits, the refusal note
    /// while the turn it refers to still streams.
    pub(super) fn input_notes(&self) -> Vec<&'static str> {
        let queued = self.pending.queued.as_ref().map(|_| "QUEUED");
        let note = self.pending.note.filter(|_| self.is_streaming());
        queued.into_iter().chain(note).collect()
    }

    /// Bracketed paste (#970): into the composer only when typing would be
    /// accepted — never under an overlay or modal, mid-teardown, or after
    /// the session ended.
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
        self.stream_started_at = None;
        self.stream_chunks = 0;
        self.turn_count += 1;
        self.pending.note = None;
        ScreenAction::SendInteractionTurn {
            issue_number: self.issue_number,
            prompt: content,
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
