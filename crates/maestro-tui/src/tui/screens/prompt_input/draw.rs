use super::PromptInputScreen;
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

impl PromptInputScreen {
    /// Footer hints (#1258). `Ctrl+U` shows only when the prompt names two or
    /// more issues.
    pub(super) fn footer_hints_impl(&self) -> Vec<(&'static str, &'static str)> {
        // The `IconId::ArrowUp` / `ArrowDown` pair, joined.
        let history = if crate::icon_mode::use_nerd_font() {
            "↑/↓"
        } else {
            "^/v"
        };
        let mut hints = vec![("Enter", "Submit")];
        if self.detected_issue_numbers.len() >= 2 {
            hints.push(("Ctrl+U", "Unified PR"));
        }
        hints.extend([
            ("Ctrl+J", "New line"),
            (history, "History"),
            ("Ctrl+V", "Paste"),
            ("Tab", "Switch"),
            ("Esc", "Cancel"),
        ]);
        hints
    }

    pub(super) fn draw_impl(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let show_toggle = self.detected_issue_numbers.len() >= 2;
        let toggle_height = if show_toggle { 1 } else { 0 };
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(6),                // prompt editor
                Constraint::Length(toggle_height), // unified PR toggle (conditional)
                Constraint::Length(8),             // image list
                Constraint::Length(1),             // "Options:" label (#919)
                Constraint::Length(1),             // Produce PR checkbox
                Constraint::Length(1),             // Interaction checkbox
                Constraint::Length(1),             // keybinds bar
            ])
            .split(area);

        // Prompt editor — the canonical Input renders, highlights and places
        // the cursor (#969).
        let editor_title = match self.history_indicator() {
            Some(ref indicator) => format!("Compose Prompt [history {}]", indicator),
            None => "Compose Prompt".to_string(),
        };
        let editor_block = theme.styled_block(&editor_title, self.is_prompt_editor_focused());
        let inner = editor_block.inner(chunks[0]);
        f.render_widget(editor_block, chunks[0]);
        crate::tui::widgets::input::render(
            &self.editor,
            f,
            inner,
            theme,
            self.is_prompt_editor_focused(),
        );

        // Image list
        let image_title = format!("Attachments ({})", self.image_paths.len());
        let image_block = theme.styled_block(&image_title, self.is_image_list_focused());

        let mut lines: Vec<Line> = Vec::new();
        if self.image_paths.is_empty() && !self.editing_image_path {
            lines.push(Line::from(Span::styled(
                "  (no images attached)",
                Style::default().fg(theme.text_secondary),
            )));
        }
        for (i, path) in self.image_paths.iter().enumerate() {
            let style = if i == self.selected_image && self.is_image_list_focused() {
                Style::default()
                    .fg(theme.accent_success)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.text_primary)
            };
            let prefix = if i == self.selected_image && self.is_image_list_focused() {
                " > "
            } else {
                "   "
            };
            lines.push(Line::from(Span::styled(
                format!("{}{}", prefix, path),
                style,
            )));
        }
        if self.editing_image_path {
            lines.push(Line::from(vec![
                Span::styled("  Path: ", Style::default().fg(theme.accent_warning)),
                Span::styled(
                    &self.image_path_input,
                    Style::default().fg(theme.text_primary),
                ),
                Span::styled("_", Style::default().fg(theme.accent_success)),
            ]));
            if let Some(ref err) = self.image_path_error {
                lines.push(Line::from(Span::styled(
                    format!("  ⚠ {err}"),
                    Style::default().fg(theme.accent_error),
                )));
            }
        }
        if self.is_image_list_focused() && !self.editing_image_path {
            lines.push(Line::from(Span::styled(
                "  [a] Add   [d] Remove   [Ctrl+V] Paste",
                Style::default().fg(theme.text_secondary),
            )));
        }

        // Unified PR toggle (conditional)
        if show_toggle {
            crate::tui::widgets::unified_pr_toggle::draw_unified_pr_toggle(
                f,
                chunks[1],
                self.unified_pr,
                theme,
            );
        }

        let image_list = Paragraph::new(lines).block(image_block);
        f.render_widget(image_list, chunks[2]);

        // Launch options (#919) — same rows + keymap as the issue dialog.
        let options_label = Paragraph::new(Line::from(Span::styled(
            "Options:",
            Style::default().fg(theme.text_secondary),
        )));
        f.render_widget(options_label, chunks[3]);
        crate::tui::widgets::unified_pr_toggle::draw_checkbox(
            f,
            chunks[4],
            self.produce_pr,
            self.is_produce_pr_focused(),
            "Produce PR — session ends when a linked PR is created",
            theme,
        );
        crate::tui::widgets::unified_pr_toggle::draw_checkbox(
            f,
            chunks[5],
            self.interaction,
            self.is_interaction_focused(),
            "Interaction — chat with the agent; session stays alive",
            theme,
        );

        // Status message; key hints live in the footer (#1258).
        if let Some(ref msg) = self.status_message {
            let status = Paragraph::new(Line::from(Span::styled(
                format!(" {} ", msg),
                Style::default().fg(theme.accent_warning),
            )));
            f.render_widget(status, chunks[6]);
        }
    }
}
