//! Mid-string edit + paste tests for the PRD edit buffer (#972).
//!
//! Extracted from `input.rs` to keep that file under the 400-line cap.
//! Hand-rolled `String`+cursor could not pass these: no arrow keys, no
//! mid-string insert, no paste. `Input::single_line` handles all.

#![cfg(test)]

use super::input::{handle_event, handle_key};
use super::state::{EditTarget, PrdScreen, PrdSection};
use crate::prd::model::Prd;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

#[test]
fn left_arrow_moves_cursor_mid_string() {
    let mut s = PrdScreen::new();
    s.focus = PrdSection::Goals;
    let mut p = Prd::new();
    handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
    for c in "abc".chars() {
        handle_key(&mut s, &mut p, key(KeyCode::Char(c)));
    }
    // Move cursor left once: should be between 'b' and 'c'.
    handle_key(&mut s, &mut p, key(KeyCode::Left));
    // Insert 'X' at cursor: result should be "abXc".
    handle_key(&mut s, &mut p, key(KeyCode::Char('X')));
    if let Some(EditTarget::NewGoal { buffer }) = &s.edit {
        assert_eq!(buffer.text(), "abXc");
    } else {
        panic!("expected edit target");
    }
}

#[test]
fn paste_inserts_at_cursor_position() {
    let mut s = PrdScreen::new();
    s.focus = PrdSection::Goals;
    let mut p = Prd::new();
    handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
    for c in "ac".chars() {
        handle_key(&mut s, &mut p, key(KeyCode::Char(c)));
    }
    // Move cursor left once (between 'a' and 'c').
    handle_key(&mut s, &mut p, key(KeyCode::Left));
    // Paste "bb" at cursor: result should be "abbc".
    handle_event(&mut s, &mut p, Event::Paste("bb".into()));
    if let Some(EditTarget::NewGoal { buffer }) = &s.edit {
        assert_eq!(buffer.text(), "abbc");
    } else {
        panic!("expected edit target");
    }
}
