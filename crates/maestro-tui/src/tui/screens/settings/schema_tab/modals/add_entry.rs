//! Add-entry modal: prompts for an identifier, validates it inline, and
//! returns a `ModalAction::Submit { id }` on success.
//!
//! Uses the canonical `Input` widget (#972) so mid-string edit, arrow keys,
//! and paste work correctly — the old hand-rolled `String`+cursor could not.

use crossterm::event::{Event, KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};

use crate::tui::theme::Theme;
use crate::tui::widgets::input::{Input, InputConfig, render as input_render};

use super::super::widgets::identifier::{IdentifierError, validate_identifier};
use super::{ModalAction, centered_rect};

pub struct AddEntryModal {
    pub title: String,
    pub buffer: Input,
    pub last_error: Option<IdentifierError>,
    pub existing_ids: Vec<String>,
}

impl AddEntryModal {
    pub fn new(title: impl Into<String>, existing_ids: Vec<String>) -> Self {
        Self {
            title: title.into(),
            buffer: Input::single_line(InputConfig::new()),
            last_error: None,
            existing_ids,
        }
    }

    pub fn handle_input(&mut self, key: KeyEvent) -> ModalAction {
        match key.code {
            KeyCode::Esc => ModalAction::Cancel,
            KeyCode::Enter => {
                let text = self.buffer.text();
                let existing_refs: Vec<&str> =
                    self.existing_ids.iter().map(|s| s.as_str()).collect();
                match validate_identifier(&text, &existing_refs) {
                    Ok(()) => ModalAction::Submit { id: text },
                    Err(e) => {
                        self.last_error = Some(e);
                        ModalAction::None
                    }
                }
            }
            _ => {
                // Forward everything else (chars, arrows, backspace, delete,
                // home, end, word-jump) to the canonical Input editor.
                let changed = self.buffer.input(Event::Key(key));
                if changed {
                    self.last_error = None;
                }
                ModalAction::None
            }
        }
    }

    /// Forward a raw event (key or paste) to the modal (#972).
    pub fn handle_event(&mut self, event: Event) -> ModalAction {
        match &event {
            Event::Key(key) => self.handle_input(*key),
            Event::Paste(_) => {
                let changed = self.buffer.input(event);
                if changed {
                    self.last_error = None;
                }
                ModalAction::None
            }
            _ => ModalAction::None,
        }
    }

    pub fn draw(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let centered = centered_rect(area, 60, 9);
        f.render_widget(Clear, centered);

        let block = theme
            .styled_block(&self.title, true)
            .border_style(Style::default().fg(theme.accent_info));
        let inner = block.inner(centered);
        f.render_widget(block, centered);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner);

        let prompt = Paragraph::new(Line::from(Span::styled(
            "Identifier (a-z, 0-9, -, _):",
            Style::default().fg(theme.text_primary),
        )));
        f.render_widget(prompt, chunks[0]);

        // Render the canonical Input with "> " prefix. The cursor is placed
        // by input_render when focused (always true in this modal).
        let input_area = chunks[1];
        let prefix = Span::styled("> ", Style::default().fg(theme.text_primary));
        f.render_widget(Paragraph::new(Line::from(prefix)), input_area);
        let field_area = Rect::new(
            input_area.x + 2,
            input_area.y,
            input_area.width.saturating_sub(2),
            input_area.height,
        );
        input_render(&self.buffer, f, field_area, theme, true);

        if let Some(err) = &self.last_error {
            let err_line = Line::from(Span::styled(
                err.message(),
                Style::default()
                    .fg(theme.accent_error)
                    .add_modifier(Modifier::BOLD),
            ));
            f.render_widget(Paragraph::new(err_line), chunks[3]);
        }

        let footer = Paragraph::new(Line::from(Span::styled(
            "[Enter] confirm  [Esc] cancel",
            Style::default().fg(theme.text_muted),
        )))
        .alignment(Alignment::Center);
        f.render_widget(footer, chunks[4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEventKind, KeyEventState, KeyModifiers};

    fn ev(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }
    }

    #[test]
    fn typing_populates_buffer() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        assert_eq!(m.handle_input(ev(KeyCode::Char('a'))), ModalAction::None);
        assert_eq!(m.handle_input(ev(KeyCode::Char('b'))), ModalAction::None);
        assert_eq!(m.buffer.text(), "ab");
    }

    #[test]
    fn enter_with_valid_id_returns_submit() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        m.handle_input(ev(KeyCode::Char('a')));
        let action = m.handle_input(ev(KeyCode::Enter));
        assert_eq!(action, ModalAction::Submit { id: "a".into() });
    }

    #[test]
    fn enter_with_invalid_format_sets_error_and_stays_open() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        for c in "AB".chars() {
            m.handle_input(ev(KeyCode::Char(c)));
        }
        let action = m.handle_input(ev(KeyCode::Enter));
        assert_eq!(action, ModalAction::None);
        assert!(matches!(m.last_error, Some(IdentifierError::InvalidFormat)));
    }

    #[test]
    fn enter_with_collision_sets_error() {
        let mut m = AddEntryModal::new("Add agent", vec!["gpt4".into()]);
        for c in "gpt4".chars() {
            m.handle_input(ev(KeyCode::Char(c)));
        }
        let action = m.handle_input(ev(KeyCode::Enter));
        assert_eq!(action, ModalAction::None);
        assert!(matches!(m.last_error, Some(IdentifierError::Collision(_))));
    }

    #[test]
    fn error_clears_on_next_char() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        m.handle_input(ev(KeyCode::Char('A')));
        m.handle_input(ev(KeyCode::Enter));
        assert!(m.last_error.is_some());
        m.handle_input(ev(KeyCode::Char('b')));
        assert!(m.last_error.is_none());
    }

    #[test]
    fn esc_returns_cancel() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        assert_eq!(m.handle_input(ev(KeyCode::Esc)), ModalAction::Cancel);
    }

    #[test]
    fn backspace_clears_error_too() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        m.handle_input(ev(KeyCode::Char('A')));
        m.handle_input(ev(KeyCode::Enter));
        assert!(m.last_error.is_some());
        m.handle_input(ev(KeyCode::Backspace));
        assert!(m.last_error.is_none());
    }

    // ── Mid-string edit + paste (#972) ────────────────────────────────────
    // Hand-rolled String+cursor could not pass these: no arrow keys, no
    // mid-string insert, no paste. Input::single_line handles all.

    #[test]
    fn left_arrow_moves_cursor_mid_string() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        for c in "abc".chars() {
            m.handle_input(ev(KeyCode::Char(c)));
        }
        // Move cursor left once: between 'b' and 'c'.
        m.handle_input(ev(KeyCode::Left));
        // Insert 'X' at cursor: result should be "abXc".
        m.handle_input(ev(KeyCode::Char('X')));
        assert_eq!(m.buffer.text(), "abXc");
    }

    #[test]
    fn paste_inserts_at_cursor_position() {
        let mut m = AddEntryModal::new("Add agent", vec![]);
        for c in "ac".chars() {
            m.handle_input(ev(KeyCode::Char(c)));
        }
        // Move cursor left once (between 'a' and 'c').
        m.handle_input(ev(KeyCode::Left));
        // Paste "bb" at cursor: result should be "abbc".
        m.handle_event(Event::Paste("bb".into()));
        assert_eq!(m.buffer.text(), "abbc");
    }
}
