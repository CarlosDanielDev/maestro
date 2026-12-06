//! A labelled single-line setting (#1725): `label: value`, Enter to edit.
//! The text lives in the canonical `Input`, so arrows, Home/End, word-jump
//! and paste work, and the edit row draws the real terminal cursor through
//! `widgets::input::render`. Replaces the hand-rolled `TextInput` in the
//! Settings schema fields.

use crossterm::event::{Event, KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::tui::screens::settings::validation::{ValidationFeedback, ValidationSeverity};
use crate::tui::theme::Theme;

use super::input::{Input, InputConfig, render};
use super::{WidgetAction, focused_selection_style};

pub struct TextField {
    pub label: String,
    input: Input,
    /// The value as loaded or set, byte for byte, until the user edits it.
    /// `Input` is single-line and collapses newlines, so reading it back
    /// would flatten a multi-line config string nobody touched.
    raw: Option<String>,
    pub editing: bool,
    /// Read-only display mode: never enters editing, ignores typing and
    /// paste. A placeholder for dynamic-kind entry fields with no editor.
    pub read_only: bool,
}

impl TextField {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: label.into(),
            input: Input::single_line(InputConfig::new().initial(value.as_str())),
            raw: Some(value),
            editing: false,
            read_only: false,
        }
    }

    pub fn with_read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    /// The raw value until the first edit, then the `Input` text.
    pub fn value(&self) -> String {
        self.raw.clone().unwrap_or_else(|| self.input.text())
    }

    /// Replace the text; the cursor moves to the end.
    pub fn set_value(&mut self, value: &str) {
        self.input.set_text(value);
        self.raw = Some(value.to_string());
    }

    pub fn handle_input(&mut self, key: KeyEvent) -> WidgetAction {
        if self.read_only {
            return WidgetAction::None;
        }
        if !self.editing {
            if key.code == KeyCode::Enter {
                self.editing = true;
                return WidgetAction::RequestInsertMode;
            }
            return WidgetAction::None;
        }
        if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
            self.editing = false;
            return WidgetAction::RequestNormalMode;
        }
        self.feed(Event::Key(key))
    }

    /// Bracketed paste, only while editing.
    pub fn handle_paste(&mut self, text: &str) -> WidgetAction {
        if self.read_only || !self.editing {
            return WidgetAction::None;
        }
        self.feed(Event::Paste(text.to_string()))
    }

    /// `Changed` only when the text changed; a cursor move is `None`.
    fn feed(&mut self, event: Event) -> WidgetAction {
        let before = self.input.text();
        self.input.input(event);
        if self.input.text() == before {
            WidgetAction::None
        } else {
            self.raw = None;
            WidgetAction::Changed
        }
    }

    pub fn draw(
        &self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        focused: bool,
        validation: Option<&ValidationFeedback>,
    ) {
        let label_style = match validation.map(|v| v.severity) {
            Some(ValidationSeverity::Error) => Style::default()
                .fg(theme.accent_error)
                .add_modifier(Modifier::BOLD),
            Some(ValidationSeverity::Warning) => Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
            _ if focused => focused_selection_style(theme),
            _ => Style::default().fg(theme.text_primary),
        };
        let prefix = format!("{}: ", self.label);
        let prefix_w = prefix.chars().count() as u16;

        if self.editing {
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(prefix, label_style))),
                area,
            );
            if area.width > prefix_w {
                let field = Rect::new(area.x + prefix_w, area.y, area.width - prefix_w, 1);
                render(&self.input, f, field, theme, true);
            }
        } else {
            let value_style = if focused {
                focused_selection_style(theme)
            } else {
                Style::default().fg(theme.text_secondary)
            };
            let line = Line::from(vec![
                Span::styled(prefix, label_style),
                Span::styled(self.value(), value_style),
            ]);
            f.render_widget(Paragraph::new(line), area);
        }

        // Inline error/warning message on the next line.
        if let Some(fb) = validation
            && !fb.message.is_empty()
            && area.height > 1
        {
            let msg_area = Rect {
                y: area.y + 1,
                height: 1,
                ..area
            };
            let color = match fb.severity {
                ValidationSeverity::Error => theme.accent_error,
                ValidationSeverity::Warning => theme.accent_warning,
                ValidationSeverity::Valid => theme.text_muted,
            };
            let padding = " ".repeat(prefix_w as usize);
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    format!("{}{}", padding, fb.message),
                    Style::default().fg(color),
                ))),
                msg_area,
            );
        }
    }
}

#[cfg(test)]
#[path = "text_field_tests.rs"]
mod tests;
