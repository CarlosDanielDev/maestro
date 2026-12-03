//! End chat asks with the shared `TypedConfirm` (#1293): the issue number
//! must be typed before the worktree and branch are removed.

use super::*;
use crate::session::interaction::TurnState;
use crate::tui::screens::test_helpers::{key_event, key_event_with_modifiers};
use crossterm::event::{KeyCode, KeyModifiers};

fn ctrl_w() -> Event {
    key_event_with_modifiers(KeyCode::Char('w'), KeyModifiers::CONTROL)
}

fn press(s: &mut InteractionScreen, code: KeyCode) -> ScreenAction {
    s.handle_input(&key_event(code), InputMode::Insert)
}

fn drawn(s: &mut InteractionScreen, w: u16, h: u16) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| s.draw_impl(f, f.area(), &theme)).unwrap();
    format!("{:?}", terminal.backend())
}

#[test]
fn interaction_end_chat_typed() {
    let mut s = InteractionScreen::test_fixture(
        1293,
        true,
        TurnState::Idle,
        Vec::new(),
        "/tmp/maestro/issue-1293",
    );
    s.view.pr_linked = Some(9);

    assert_eq!(
        s.handle_input(&ctrl_w(), InputMode::Insert),
        ScreenAction::None
    );
    assert!(s.quit_modal_is_open(), "Ctrl+W opens the End chat dialog");
    let dialog = drawn(&mut s, 100, 30);
    for text in [
        "End chat",
        "Type 1293 to confirm",
        "/tmp/maestro/issue-1293",
        "feat/issue-1293",
        "PR #9",
    ] {
        assert!(dialog.contains(text), "missing {text:?}:\n{dialog}");
    }

    // The old one-key answers do nothing now, even with a linked PR.
    assert_eq!(press(&mut s, KeyCode::Char('y')), ScreenAction::None);
    assert_eq!(press(&mut s, KeyCode::Enter), ScreenAction::None);
    assert!(s.quit_modal_is_open());

    // Esc cancels the dialog, never the screen.
    assert_eq!(press(&mut s, KeyCode::Esc), ScreenAction::None);
    assert!(!s.quit_modal_is_open());

    s.handle_input(&ctrl_w(), InputMode::Insert);
    for c in "1293".chars() {
        assert_eq!(press(&mut s, KeyCode::Char(c)), ScreenAction::None);
    }
    assert_eq!(
        press(&mut s, KeyCode::Enter),
        ScreenAction::QuitInteraction { issue_number: 1293 }
    );
    assert!(!s.quit_modal_is_open());
}

#[test]
fn end_chat_without_worktree_says_nothing_is_deleted() {
    let mut s = InteractionScreen::test_fixture(7, false, TurnState::Idle, Vec::new(), ".");
    s.handle_input(&ctrl_w(), InputMode::Insert);
    let dialog = drawn(&mut s, 80, 24);
    assert!(dialog.contains("nothing is deleted"), "{dialog}");
    assert!(dialog.contains("Type 7 to confirm"), "{dialog}");
}

#[test]
fn end_chat_rows_say_what_is_true_about_pr_and_queue() {
    let mut s = InteractionScreen::test_fixture(
        42,
        true,
        TurnState::Streaming,
        Vec::new(),
        "/tmp/maestro/issue-42",
    );
    s.view.queued = Some("also add tests".into());
    s.handle_input(&ctrl_w(), InputMode::Insert);
    let dialog = drawn(&mut s, 100, 30);
    assert!(
        !dialog.contains("any remote branch or PR"),
        "no PR exists, so the dialog must not promise one is kept:\n{dialog}"
    );
    assert!(dialog.contains("no PR was created"), "{dialog}");
    assert!(dialog.contains("queued message"), "{dialog}");
}
