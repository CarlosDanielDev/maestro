use super::*;
use crossterm::event::KeyModifiers;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn editing(value: &str) -> TextField {
    let mut w = TextField::new("name", value);
    assert_eq!(
        w.handle_input(key(KeyCode::Enter)),
        WidgetAction::RequestInsertMode
    );
    w
}

#[test]
fn enter_starts_and_esc_or_enter_ends_editing() {
    let mut w = editing("hello");
    assert!(w.editing);
    assert_eq!(
        w.handle_input(key(KeyCode::Esc)),
        WidgetAction::RequestNormalMode
    );
    assert!(!w.editing);
    let mut w = editing("hello");
    assert_eq!(
        w.handle_input(key(KeyCode::Enter)),
        WidgetAction::RequestNormalMode
    );
    assert_eq!(w.value(), "hello", "Enter never types a newline");
}

#[test]
fn not_editing_ignores_chars_and_paste() {
    let mut w = TextField::new("name", "hello");
    assert_eq!(w.handle_input(key(KeyCode::Char('x'))), WidgetAction::None);
    assert_eq!(w.handle_paste("x"), WidgetAction::None);
    assert_eq!(w.value(), "hello");
}

#[test]
fn typing_mid_string_after_left() {
    let mut w = editing("ac");
    assert_eq!(w.handle_input(key(KeyCode::Left)), WidgetAction::None);
    assert_eq!(
        w.handle_input(key(KeyCode::Char('b'))),
        WidgetAction::Changed
    );
    assert_eq!(w.value(), "abc");
}

#[test]
fn backspace_at_start_is_not_a_change() {
    let mut w = editing("abc");
    w.handle_input(key(KeyCode::Home));
    assert_eq!(w.handle_input(key(KeyCode::Backspace)), WidgetAction::None);
    assert_eq!(w.handle_input(key(KeyCode::Delete)), WidgetAction::Changed);
    assert_eq!(w.value(), "bc");
}

#[test]
fn paste_inserts_at_cursor_and_collapses_newlines() {
    let mut w = editing("ad");
    w.handle_input(key(KeyCode::Left));
    assert_eq!(w.handle_paste("b\nc"), WidgetAction::Changed);
    assert_eq!(w.value(), "ab cd");
}

#[test]
fn read_only_refuses_edit_typing_and_paste() {
    let mut w = TextField::new("teams.docs.role_overrides", "(read-only)").with_read_only();
    assert_eq!(w.handle_input(key(KeyCode::Enter)), WidgetAction::None);
    assert!(!w.editing);
    w.editing = true;
    assert_eq!(w.handle_input(key(KeyCode::Char('x'))), WidgetAction::None);
    assert_eq!(w.handle_paste("x"), WidgetAction::None);
    assert_eq!(w.value(), "(read-only)");
}

#[test]
fn set_value_replaces_text() {
    let mut w = TextField::new("name", "old");
    w.set_value("new");
    assert_eq!(w.value(), "new");
}

#[test]
fn multiline_value_is_kept_until_edited_then_flattened() {
    let mut w = TextField::new("guardrail_prompt", "a\nb");
    assert_eq!(w.value(), "a\nb", "untouched value stays byte-identical");
    w.handle_input(key(KeyCode::Enter));
    w.handle_input(key(KeyCode::Left));
    assert_eq!(w.value(), "a\nb", "a cursor move is not an edit");
    w.handle_input(key(KeyCode::End));
    w.handle_input(key(KeyCode::Char('c')));
    assert_eq!(w.value(), "a bc", "an edit takes the single-line text");
}
