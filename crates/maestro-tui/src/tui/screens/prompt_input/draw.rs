use super::{IssueLink, PromptInputScreen, SettingsRow};
use crate::tui::ds::money::money;
use crate::tui::theme::Theme;
use crate::tui::widgets::launch_dialog::sections::radio;
use crate::tui::widgets::launch_dialog::{self, LaunchMode};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

impl PromptInputScreen {
    /// Footer hints (#1258). `⌃S` comes first and `Enter` is listed as a
    /// newline so the change is found (#1271, §02.10).
    pub(super) fn footer_hints_impl(&self) -> Vec<(&'static str, &'static str)> {
        if let Some(dialog) = self.launch_dialog.as_ref() {
            return dialog.footer_hints();
        }
        if self.is_settings_focused() {
            return vec![
                ("⌃S", "Review & run"),
                ("↑/↓", "Row"),
                ("←/→", "Change"),
                ("Tab", "Switch"),
                ("Esc", "Back"),
            ];
        }
        // The `IconId::ArrowUp` / `ArrowDown` pair, joined.
        let history = if crate::icon_mode::use_nerd_font() {
            "↑/↓"
        } else {
            "^/v"
        };
        vec![
            ("⌃S", "Review & run"),
            ("Enter", "New line"),
            (history, "History"),
            ("Ctrl+V", "Paste"),
            ("Tab", "Switch"),
            ("Esc", "Back"),
        ]
    }

    pub(super) fn draw_impl(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(6),    // prompt editor
                Constraint::Length(8), // image list
                Constraint::Length(7), // Run settings strip (#1271)
                Constraint::Length(1), // status line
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

        let image_list = Paragraph::new(lines).block(image_block);
        f.render_widget(image_list, chunks[1]);

        self.draw_run_settings(f, chunks[2], theme);

        // Status message; key hints live in the footer (#1258).
        if let Some(ref msg) = self.status_message {
            let status = Paragraph::new(Line::from(Span::styled(
                format!(" {} ", msg),
                Style::default().fg(theme.accent_warning),
            )));
            f.render_widget(status, chunks[3]);
        }

        if let Some(dialog) = self.launch_dialog.as_ref() {
            launch_dialog::draw(f, area, dialog, theme);
        }
    }

    /// Run settings (#1271, §02.10): what `⌃S` will launch. Issue and Mode
    /// change here; Agent, Where and Cost are stated. Mode says it is not
    /// applied to prompt sessions yet (`PROMPT_MODE_NOT_APPLIED`).
    fn draw_run_settings(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let focused = self.is_settings_focused();
        let block = theme.styled_block("Run settings", focused);
        let muted = Style::default().fg(theme.text_secondary);
        let text = Style::default().fg(theme.text_primary);
        let id = Style::default().fg(theme.accent_identifier);
        let row = |label: &str, at: Option<SettingsRow>, mut spans: Vec<Span<'static>>| {
            let lit = focused && at == Some(self.settings_row);
            let mut head = vec![
                Span::styled(
                    if lit { "▌" } else { " " },
                    Style::default().fg(theme.border_active),
                ),
                Span::styled(format!("{label:<7}"), muted),
            ];
            head.append(&mut spans);
            let line = Line::from(head);
            if lit {
                line.style(Style::default().bg(theme.selection_bg))
            } else {
                line
            }
        };

        let issue = if self.detected_issue_numbers.len() >= 2 {
            let on = self.link == IssueLink::OnePr;
            vec![
                radio(!on, theme),
                Span::styled("mention only   ", if on { muted } else { text }),
                radio(on, theme),
                Span::styled(self.one_pr_words(), if on { text } else { muted }),
            ]
        } else {
            vec![Span::styled(self.link_words(), muted)]
        };
        let mode: LaunchMode = self.mode;
        let model = if self.launch_budget.model.is_empty() {
            "default model".to_string()
        } else {
            self.launch_budget.model.clone()
        };
        let agent = if self.agent.is_empty() {
            "default agent".to_string()
        } else {
            self.agent.clone()
        };
        let branch = self.launch_branch();
        let slug = branch.trim_start_matches("maestro/").to_string();
        let lines = vec![
            row("Issue", Some(SettingsRow::Issue), issue),
            row(
                "Mode",
                Some(SettingsRow::Mode),
                vec![
                    Span::styled(
                        format!("{:<18}", mode.label()),
                        text.add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        launch_dialog::PROMPT_MODE_NOT_APPLIED,
                        Style::default().fg(theme.accent_warning),
                    ),
                ],
            ),
            row(
                "Agent",
                None,
                vec![
                    Span::styled(agent, text),
                    Span::styled(" · ", muted),
                    Span::styled(model, Style::default().fg(theme.accent_info)),
                ],
            ),
            row(
                "Where",
                None,
                vec![
                    Span::styled(format!(".maestro/worktrees/{slug}"), id),
                    Span::styled("  branch ", muted),
                    Span::styled(branch, id),
                ],
            ),
            row("Cost", None, self.cost_spans(theme)),
        ];
        f.render_widget(Paragraph::new(lines).block(block), area);
    }

    /// `est ≥ $0.50 · stops at $5.00 · $38.00 left`, the launch dialog's
    /// numbers; `!` in warning colour when less than one cap is left.
    fn cost_spans(&self, theme: &Theme) -> Vec<Span<'static>> {
        let b = &self.launch_budget;
        let muted = Style::default().fg(theme.text_secondary);
        if b.per_session_usd <= 0.0 {
            return vec![Span::styled("no per-session cap set", muted)];
        }
        let mut spans = vec![
            Span::styled(
                format!("est ≥ {}", money(Some(b.estimate_each()))),
                Style::default().fg(theme.text_primary),
            ),
            Span::styled(
                format!(" · stops at {}", money(Some(b.per_session_usd))),
                muted,
            ),
        ];
        if b.total_usd > 0.0 {
            let left = b.total_usd - b.spent;
            let style = if left < b.per_session_usd {
                Style::default().fg(theme.accent_warning)
            } else {
                muted
            };
            let mark = if left < b.per_session_usd { "! " } else { "" };
            spans.push(Span::styled(
                format!(" · {mark}{} left", money(Some(left))),
                style,
            ));
        }
        spans
    }
}
