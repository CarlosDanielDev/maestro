//! Tests for the Interaction composer on the canonical `Input` (#970).

use super::layout::INPUT_HEIGHT;
use super::view_state::InteractionView;
use super::*;
use crate::tui::screens::test_helpers::{key_event, key_event_with_modifiers};
use crate::tui::widgets::input::Input;
use crate::tui::widgets::input::highlight::HighlightSet;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

fn with_state(turn_state: TurnState) -> InteractionScreen {
    let mut s = InteractionScreen::new();
    s.set_view(InteractionView {
        turn_state,
        ..InteractionView::default()
    });
    s
}

fn type_text(s: &mut InteractionScreen, text: &str) {
    for c in text.chars() {
        s.handle_input(&key_event(KeyCode::Char(c)), InputMode::Insert);
    }
}

fn paste(text: &str) -> Event {
    Event::Paste(text.to_string())
}

#[test]
fn interaction_editor_is_input() {
    let s = InteractionScreen::new();
    let editor: &Input = &s.editor;
    assert!(!editor.is_single_line(), "the composer keeps newlines");
    assert!(editor.clipboard_on(), "Ctrl+V and palette copy are on");
    assert_eq!(editor.placeholder(), "Type a prompt to begin…");
    // `focused_input` returns the composer. Not reachable from the ⌃K
    // palette yet: this screen is always Insert, so ⌃K never opens it.
    let focused = s.focused_input().expect("composer is the focused field");
    assert!(std::ptr::eq(focused, editor));
}

#[test]
fn interaction_streaming_composer_usable() {
    // #1293 replaced the #970 lock: mid-turn, typing, newline and paste go
    // into the composer, and Enter queues the draft instead of sending it.
    let mut s = with_state(TurnState::Streaming);
    type_text(&mut s, "hi");
    s.handle_input(&paste(" pasted"), InputMode::Insert);
    let newline = key_event_with_modifiers(KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(
        s.handle_input(&newline, InputMode::Insert),
        ScreenAction::None
    );
    type_text(&mut s, "x");
    assert_eq!(
        s.handle_input(&key_event(KeyCode::Enter), InputMode::Insert),
        ScreenAction::QueueInteractionTurn {
            issue_number: 0,
            prompt: "hi pasted\nx".to_string(),
        }
    );
    assert_eq!(s.editor_text(), "", "queueing clears the composer");

    // Back to Idle: typing, newline, paste and Enter-to-send work again.
    s.set_view(InteractionView::default());
    type_text(&mut s, "a");
    s.handle_input(&newline, InputMode::Insert);
    s.handle_input(&paste("b\nc"), InputMode::Insert);
    assert_eq!(s.editor_text(), "a\nb\nc");
    let sent = s.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
    assert_eq!(
        sent,
        ScreenAction::SendInteractionTurn {
            issue_number: 0,
            prompt: "a\nb\nc".to_string(),
        }
    );
    assert_eq!(s.editor_text(), "", "send clears the composer");
}

#[test]
fn interaction_paste_ignored_when_blocked() {
    type Blocker = fn(&mut InteractionScreen);
    let blockers: [(&str, Blocker); 4] = [
        ("end chat dialog", |s| {
            s.end_confirm = Some(s.end_chat_confirm())
        }),
        ("diff review", |s| s.open_diff_review("")),
        ("teardown", |s| s.teardown_in_flight = true),
        ("terminated", |s| s.force_terminated_userquit_for_test()),
    ];
    for (name, block) in blockers {
        let mut s = InteractionScreen::new();
        block(&mut s);
        s.handle_input(&paste("x"), InputMode::Insert);
        assert_eq!(s.editor_text(), "", "paste must not type under {name}");
    }
}

#[test]
fn interaction_input_highlights() {
    let mut s = InteractionScreen::new();
    assert_eq!(s.editor.highlight(), Some(HighlightSet::ALL));
    type_text(&mut s, "#946 @carlos");

    let (w, h) = (80, 24);
    let theme = Theme::dark();
    let mut term = Terminal::new(TestBackend::new(w, h)).expect("test backend");
    term.draw(|f| s.draw(f, f.area(), &theme)).expect("draw");
    let buf = term.backend().buffer();
    // First text row inside the input box (one border row, one border col).
    let y = h - INPUT_HEIGHT + 1;
    let row: String = (1..13).map(|x| buf[(x, y)].symbol()).collect();
    assert_eq!(row, "#946 @carlos");
    assert_eq!(buf[(1, y)].fg, theme.accent_identifier, "issue ref");
    assert_eq!(buf[(6, y)].fg, theme.accent_identifier, "mention");
    assert_eq!(buf[(5, y)].fg, theme.text_primary, "plain gap");
}

#[test]
fn interaction_placeholder_only_on_one_empty_row() {
    let theme = Theme::dark();
    let (w, h) = (80, 24);
    let y = h - INPUT_HEIGHT + 1;
    let draw = |s: &mut InteractionScreen| {
        let mut term = Terminal::new(TestBackend::new(w, h)).expect("test backend");
        term.draw(|f| s.draw(f, f.area(), &theme)).expect("draw");
        let row: String = (1..24)
            .map(|x| term.backend().buffer()[(x, y)].symbol().to_string())
            .collect();
        let cursor = term.get_cursor_position().expect("cursor");
        (row, (cursor.x, cursor.y))
    };
    let mut s = InteractionScreen::new();
    assert_eq!(
        draw(&mut s),
        ("Type a prompt to begin…".to_string(), (1, y))
    );
    // Shift+Enter on an empty composer: no hint, caret on the second row.
    let newline = key_event_with_modifiers(KeyCode::Enter, KeyModifiers::SHIFT);
    s.handle_input(&newline, InputMode::Insert);
    assert_eq!(draw(&mut s), (" ".repeat(23), (1, y + 1)));
}

#[test]
fn interaction_focused_input_none_when_blocked() {
    // #1657 opens the ⌃K palette whenever `focused_input` is Some: the
    // composer must not be offered under a dialog, overlay, teardown or
    // after the end. A streaming turn keeps it (typing works mid-turn).
    type Blocker = fn(&mut InteractionScreen);
    let blockers: [(&str, Blocker); 4] = [
        ("end chat dialog", |s| {
            s.end_confirm = Some(s.end_chat_confirm())
        }),
        ("diff review", |s| s.open_diff_review("")),
        ("teardown", |s| s.teardown_in_flight = true),
        ("terminated", |s| s.force_terminated_userquit_for_test()),
    ];
    for (name, block) in blockers {
        let mut s = InteractionScreen::new();
        block(&mut s);
        assert!(s.focused_input().is_none(), "composer offered under {name}");
    }
    assert!(with_state(TurnState::Streaming).focused_input().is_some());
    assert!(InteractionScreen::new().focused_input().is_some());
}
