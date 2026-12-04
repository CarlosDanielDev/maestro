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
    // `focused_input` returns the composer: ⌃K opens the palette over it
    // and `copy input` copies it (#1657).
    let focused = s.focused_input().expect("composer is the focused field");
    assert!(std::ptr::eq(focused, editor));
}

#[test]
fn interaction_streaming_composer_editable() {
    // #1665: typing, newline and paste work mid-turn; ⏎ queues the text.
    let mut s = with_state(TurnState::Streaming);
    type_text(&mut s, "q");
    let newline = key_event_with_modifiers(KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(
        s.handle_input(&newline, InputMode::Insert),
        ScreenAction::None
    );
    s.handle_input(&paste("r"), InputMode::Insert);
    assert_eq!(s.editor_text(), "q\nr", "the composer stays live mid-turn");
    assert_eq!(
        s.handle_input(&key_event(KeyCode::Enter), InputMode::Insert),
        ScreenAction::None
    );
    assert_eq!(
        s.editor_text(),
        "",
        "⏎ mid-turn moves the text to the queue"
    );

    // Idle: typing, newline, paste work; ⏎ sends a kept queue first.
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
            prompt: "q\nr\na\nb\nc".to_string(),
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
    // composer is offered only when typing is accepted — not under a
    // dialog, overlay, teardown, or after the end. A streaming turn no
    // longer blocks it (#1665).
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
    assert!(InteractionScreen::new().focused_input().is_some());
    assert!(
        with_state(TurnState::Streaming).focused_input().is_some(),
        "the composer is offered mid-turn"
    );
}

/// Read side for the end-to-end copy: `copy input` never reads.
struct NoRead;

impl crate::tui::screens::prompt_input::ClipboardProvider for NoRead {
    fn read(&self) -> crate::tui::screens::prompt_input::ClipboardContent {
        crate::tui::screens::prompt_input::ClipboardContent::Empty
    }
}

/// #1657: type into the composer, ⌃K, pick `copy input`, ⏎: the buffer is on
/// the clipboard and the copy toast says so on screen.
#[tokio::test]
async fn interaction_copy_input_end_to_end() {
    use crate::tui::app::TuiMode;
    use crate::tui::clipboard::testing::MockClipboard;
    use crate::tui::input_handler::handle_key;
    use crate::tui::widgets::input::InputClipboard;
    use crossterm::event::KeyEvent;

    let writer = MockClipboard::new();
    let mut screen = InteractionScreen::new();
    screen.editor.set_clipboard(InputClipboard::new(
        Box::new(NoRead),
        Box::new(writer.clone()),
    ));
    let mut app = crate::tui::make_test_app("interaction-copy-input-1657");
    app.tui_mode = TuiMode::Interaction;
    app.screen_state.interaction_screen = Some(screen);
    let press = |code, modifiers| KeyEvent::new(code, modifiers);

    for c in "fix #12".chars() {
        handle_key(&mut app, press(KeyCode::Char(c), KeyModifiers::NONE)).await;
    }
    handle_key(&mut app, press(KeyCode::Char('k'), KeyModifiers::CONTROL)).await;
    for c in "copy input".chars() {
        handle_key(&mut app, press(KeyCode::Char(c), KeyModifiers::NONE)).await;
    }
    let palette = app.palette.as_ref().expect("⌃K opens the palette");
    assert_eq!(palette.matches()[0].0.label, "copy input");
    handle_key(&mut app, press(KeyCode::Enter, KeyModifiers::NONE)).await;

    assert!(app.palette.is_none(), "⏎ closes the palette");
    assert_eq!(writer.recorded_writes(), vec!["fix #12"]);
    let toast = app.copy_toast.as_ref().expect("feedback on screen");
    assert_eq!(toast.message, "copied 7 chars");
    let editor = app.screen_state.interaction_screen.as_ref().unwrap();
    assert_eq!(editor.editor_text(), "fix #12", "copy leaves the buffer");

    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|f| crate::tui::ui::draw(f, &mut app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("copied 7 chars"), "the toast is drawn");
}
