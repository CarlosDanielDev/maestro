//! Keymap classification for the Interaction screen (#738).
//!
//! Pure decision layer: maps `(state, produce_pr, key, modifiers)` to an
//! [`InteractionIntent`] before any mutation. Keeping it a free function
//! makes the keymap exhaustively unit-testable (RUST-GUARDRAILS §7) and keeps
//! `handle_input` at one level of indentation.

use super::InteractionScreen;
use crate::session::interaction::TurnState;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crossterm::event::{KeyCode, KeyModifiers};

/// What a key press means on the Interaction screen, resolved from the
/// current state and the launch-time `produce_pr` flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InteractionIntent {
    /// `Enter` in `Idle` with a non-empty buffer — send the input as a turn.
    SendInput,
    /// `Enter` while `Streaming` — queue the input; it is sent when the turn
    /// completes (#1293). A second one appends to the queued message.
    QueueInput,
    /// `Shift+Enter` — insert a newline; do not send.
    InsertNewline,
    /// `Ctrl+P` in `Idle` with `produce_pr` — send the hard-coded pushup prompt.
    SendPushup,
    /// `Ctrl+P` when `produce_pr` is false — greyed; log and ignore.
    PushupDisabled,
    /// `Ctrl+G` — clear the input buffer (history untouched), in any state.
    /// `Ctrl+L` is the global log drawer and `Ctrl+U` the editor's undo (#1263).
    ClearInput,
    /// `Esc` — return to the Issues list (honoured in every state).
    Back,
    /// `Ctrl+W` — open the End chat `TypedConfirm` (#1293). Ctrl+Q is the
    /// global TurboQuant toggle.
    RequestQuit,
    /// `Ctrl+D` — open the read-only diff reviewer overlay (#918). Works in
    /// `Idle` and `Streaming`; greyed when no isolated worktree exists.
    OpenDiffReview,
    /// `Up` — scroll history up (any state).
    ScrollUp,
    /// `Down` — scroll history down (any state).
    ScrollDown,
    /// `PageUp` — scroll history up by one viewport (any state).
    PageUp,
    /// `PageDown` — scroll history down by one viewport (any state).
    PageDown,
    /// `End` — jump to the newest message and re-pin tail-following (any state).
    JumpToLatest,
    /// Any other key — feed it to the text editor (also mid-turn, #1293).
    FeedEditor,
    /// `Ctrl+P` while `Streaming` — the pushup prompt is never queued.
    Locked,
}

/// Classify one key press. Order matters: terminal/global keys resolve first,
/// so `Esc`, `Ctrl+W`, and scroll work in every state. Mid-turn the composer
/// stays editable and `Enter` queues instead of sending (#1293).
pub(crate) fn classify(
    turn_state: TurnState,
    terminated: bool,
    produce_pr: bool,
    code: KeyCode,
    mods: KeyModifiers,
) -> InteractionIntent {
    use InteractionIntent::*;

    // A terminated session leaves on any key (#950: terminal lifecycle is
    // screen-local; the live turn_state only models Idle/Streaming).
    if terminated {
        return Back;
    }

    // Global keys resolve before the streaming lock so the user can still
    // leave, quit, or scroll while a turn streams.
    match code {
        KeyCode::Esc => return Back,
        KeyCode::Up => return ScrollUp,
        KeyCode::Down => return ScrollDown,
        KeyCode::PageUp => return PageUp,
        KeyCode::PageDown => return PageDown,
        KeyCode::End => return JumpToLatest,
        _ => {}
    }
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    // Ctrl+W (not Ctrl+Q — that is the global TurboQuant toggle, consumed
    // before screen dispatch in input_handler).
    if ctrl && code == KeyCode::Char('w') {
        return RequestQuit;
    }
    // Ctrl+D opens the diff reviewer from Idle AND Streaming (#918) — review
    // while the agent keeps working.
    if ctrl && code == KeyCode::Char('d') {
        return OpenDiffReview;
    }

    let streaming = turn_state == TurnState::Streaming;
    if code == KeyCode::Enter {
        return match (mods.contains(KeyModifiers::SHIFT), streaming) {
            (true, _) => InsertNewline,
            (false, true) => QueueInput,
            (false, false) => SendInput,
        };
    }
    if ctrl && code == KeyCode::Char('p') {
        return match (streaming, produce_pr) {
            (true, _) => Locked,
            (false, true) => SendPushup,
            (false, false) => PushupDisabled,
        };
    }
    if ctrl && code == KeyCode::Char('g') {
        return ClearInput;
    }
    FeedEditor
}

/// The hard-coded pushup prompt sent by `Ctrl+P`. Centralised so the screen
/// and tests share one source (RUST-GUARDRAILS §12).
pub(crate) fn pushup_prompt(issue_number: u64) -> String {
    format!("Use the /pushup skill to commit, push, and open a PR for issue #{issue_number}.")
}

impl KeymapProvider for InteractionScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        let pushup = if self.pushup_enabled() {
            KeyBinding {
                key: "Ctrl+P",
                description: "Send /pushup",
            }
        } else {
            KeyBinding {
                key: "Ctrl+P",
                description: "Send /pushup (greyed: no Produce PR)",
            }
        };
        vec![KeyBindingGroup {
            title: "Interaction",
            bindings: vec![
                KeyBinding {
                    key: "Enter",
                    description: "Send (queues while the agent works)",
                },
                KeyBinding {
                    key: "Shift+Enter",
                    description: "Newline",
                },
                pushup,
                KeyBinding {
                    key: "Ctrl+D",
                    description: "Diff review",
                },
                KeyBinding {
                    key: "/",
                    description: "Search diff (in Diff review)",
                },
                KeyBinding {
                    key: "Ctrl+G",
                    description: "Clear input",
                },
                KeyBinding {
                    key: "Ctrl+W",
                    description: "End chat",
                },
                KeyBinding {
                    key: "Esc",
                    description: "Back",
                },
                KeyBinding {
                    key: "Up/Down/PgUp/PgDn",
                    description: "Scroll history",
                },
                KeyBinding {
                    key: "End",
                    description: "Jump to latest",
                },
            ],
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use InteractionIntent::*;
    use TurnState::{Idle, Streaming};

    fn ctrl(c: char) -> (KeyCode, KeyModifiers) {
        (KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    #[test]
    fn enter_idle_sends_input() {
        assert_eq!(
            classify(Idle, false, true, KeyCode::Enter, KeyModifiers::NONE),
            SendInput
        );
    }

    #[test]
    fn enter_streaming_queues() {
        assert_eq!(
            classify(Streaming, false, true, KeyCode::Enter, KeyModifiers::NONE),
            QueueInput
        );
    }

    #[test]
    fn any_key_terminated_navigates_back() {
        // #950: terminated is a screen-local bool, not a turn_state value.
        assert_eq!(
            classify(Idle, true, true, KeyCode::Enter, KeyModifiers::NONE),
            Back
        );
        assert_eq!(
            classify(Idle, true, true, KeyCode::Char('x'), KeyModifiers::NONE),
            Back
        );
    }

    #[test]
    fn shift_enter_inserts_newline() {
        assert_eq!(
            classify(Idle, false, true, KeyCode::Enter, KeyModifiers::SHIFT),
            InsertNewline
        );
    }

    #[test]
    fn ctrl_p_idle_with_produce_pr_sends_pushup() {
        let (c, m) = ctrl('p');
        assert_eq!(classify(Idle, false, true, c, m), SendPushup);
    }

    #[test]
    fn ctrl_p_idle_without_produce_pr_is_disabled() {
        let (c, m) = ctrl('p');
        assert_eq!(classify(Idle, false, false, c, m), PushupDisabled);
    }

    #[test]
    fn ctrl_p_streaming_is_locked() {
        let (c, m) = ctrl('p');
        assert_eq!(classify(Streaming, false, true, c, m), Locked);
    }

    #[test]
    fn ctrl_g_idle_clears_input() {
        let (c, m) = ctrl('g');
        assert_eq!(classify(Idle, false, true, c, m), ClearInput);
    }

    #[test]
    fn ctrl_g_streaming_clears_input() {
        let (c, m) = ctrl('g');
        assert_eq!(classify(Streaming, false, true, c, m), ClearInput);
    }

    #[test]
    fn typing_streaming_feeds_editor() {
        assert_eq!(
            classify(
                Streaming,
                false,
                true,
                KeyCode::Char('h'),
                KeyModifiers::NONE
            ),
            FeedEditor
        );
        assert_eq!(
            classify(Streaming, false, true, KeyCode::Enter, KeyModifiers::SHIFT),
            InsertNewline
        );
    }

    #[test]
    fn esc_idle_returns_back() {
        assert_eq!(
            classify(Idle, false, true, KeyCode::Esc, KeyModifiers::NONE),
            Back
        );
    }

    #[test]
    fn esc_streaming_returns_back() {
        assert_eq!(
            classify(Streaming, false, true, KeyCode::Esc, KeyModifiers::NONE),
            Back
        );
    }

    #[test]
    fn ctrl_w_idle_opens_quit_modal() {
        let (c, m) = ctrl('w');
        assert_eq!(classify(Idle, false, true, c, m), RequestQuit);
    }

    #[test]
    fn ctrl_w_streaming_opens_quit_modal() {
        let (c, m) = ctrl('w');
        assert_eq!(classify(Streaming, false, true, c, m), RequestQuit);
    }

    #[test]
    fn ctrl_q_no_longer_quits_reserved_for_global_turboquant() {
        // Ctrl+Q is the global TurboQuant toggle (input_handler), consumed
        // before screen dispatch — interaction must not also bind it.
        let (c, m) = ctrl('q');
        assert_ne!(classify(Idle, false, true, c, m), RequestQuit);
    }

    #[test]
    fn scroll_keys_work_in_every_state() {
        for state in [Idle, Streaming] {
            assert_eq!(
                classify(state, false, true, KeyCode::Up, KeyModifiers::NONE),
                ScrollUp
            );
            assert_eq!(
                classify(state, false, true, KeyCode::Down, KeyModifiers::NONE),
                ScrollDown
            );
        }
    }

    #[test]
    fn page_and_jump_keys_work_in_every_state() {
        // #988: PageUp/PageDown/End resolve before the streaming lock, so they
        // page/jump the transcript in both Idle and Streaming.
        for state in [Idle, Streaming] {
            assert_eq!(
                classify(state, false, true, KeyCode::PageUp, KeyModifiers::NONE),
                PageUp
            );
            assert_eq!(
                classify(state, false, true, KeyCode::PageDown, KeyModifiers::NONE),
                PageDown
            );
            assert_eq!(
                classify(state, false, true, KeyCode::End, KeyModifiers::NONE),
                JumpToLatest
            );
        }
    }

    #[test]
    fn plain_char_idle_feeds_editor() {
        assert_eq!(
            classify(Idle, false, true, KeyCode::Char('h'), KeyModifiers::NONE),
            FeedEditor
        );
    }

    #[test]
    fn plain_p_without_control_feeds_editor() {
        assert_eq!(
            classify(Idle, false, true, KeyCode::Char('p'), KeyModifiers::NONE),
            FeedEditor
        );
    }

    #[test]
    fn pushup_prompt_contains_issue_number_and_skill() {
        let p = pushup_prompt(42);
        assert!(p.contains("/pushup"), "got: {p}");
        assert!(p.contains("#42"), "got: {p}");
    }
}
