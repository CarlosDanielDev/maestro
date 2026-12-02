use super::{FleetBoardScreen, FleetKind, FleetRow, FleetSort};
use crate::tui::screens::adopt_picker::{draw_adopt_confirm, relative_time};
use crate::tui::theme::Theme;
use crate::tui::widgets::input;
use crate::util::sanitize::sanitize_log;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

// Every transcript-derived string (title, repo, cwd, status) passes
// `sanitize_log` here, at the render sink: ESC/BEL and the rest of the
// control range become spaces before they reach a terminal cell.

impl FleetBoardScreen {
    pub(super) fn draw_impl(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let title = match self.sort() {
            FleetSort::ActivityDesc => "Fleet Board (last active first)",
            FleetSort::StaleFirst => "Fleet Board (stale first)",
        };
        let block = theme.styled_block(title, false);
        let inner = block.inner(area);
        f.render_widget(block, area);

        if inner.height < 2 {
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner);

        self.draw_filter_line(f, chunks[0], theme);
        self.draw_privacy_note(f, chunks[1], theme);

        if self.rows_is_empty() && self.scan_id.is_some() {
            self.draw_empty_state(
                f,
                chunks[2],
                theme,
                "Scanning…",
                "Pool sessions and transcripts appear as they are read.",
            );
        } else if self.rows_is_empty() {
            self.draw_empty_state(
                f,
                chunks[2],
                theme,
                "No sessions yet",
                "Pool sessions and Claude Code transcripts under ~/.claude/projects appear here.",
            );
        } else if self.filtered_rows().is_empty() {
            self.draw_empty_state(
                f,
                chunks[2],
                theme,
                &format!("No sessions match '{}'", sanitize_log(&self.filter.text())),
                "Backspace edits the filter; Esc clears it.",
            );
        } else {
            self.draw_rows(f, chunks[2], theme);
        }

        self.draw_detail_line(f, chunks[3], theme);
        self.draw_status_line(f, chunks[4], theme);

        let cwd = self.selected_row().and_then(|row| row.cwd.as_ref());
        if let (true, Some(cwd)) = (self.confirm_pending(), cwd) {
            // The live warning shows only for a transcript inside the quiet
            // period; a stale row gets the quiet wording.
            let live = self.selected_is_live();
            draw_adopt_confirm(f, area, theme, &cwd.display().to_string(), live);
        }
    }

    /// `Filter:` label, then the canonical `Input` as the field.
    fn draw_filter_line(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let parts = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(8), Constraint::Min(1)])
            .split(area);
        let label = Line::from(Span::styled(
            "Filter: ",
            Style::default().fg(theme.text_muted),
        ));
        f.render_widget(Paragraph::new(label), parts[0]);
        input::render(&self.filter, f, parts[1], theme, true);
    }

    /// #1092: the board renders rows built from the real local ~/.claude
    /// history whenever an external or adopted row is on it, and says so in
    /// one line. A managed-only board reads nothing outside the pool, so no
    /// note — an always-on note is noise.
    fn draw_privacy_note(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        if area.height == 0 {
            return;
        }
        let reads_local_history = self
            .filtered_rows()
            .iter()
            .any(|row| row.kind != FleetKind::Managed);
        if !reads_local_history {
            return;
        }
        let line = Line::from(Span::styled(
            "Reads your real local ~/.claude history.",
            Style::default().fg(theme.text_muted),
        ));
        f.render_widget(Paragraph::new(line), area);
    }

    /// The directory of the selected row. The row shows only the repo name,
    /// so this is what the user checks before acting on it.
    fn draw_detail_line(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let text = match self.selected_row().and_then(|r| r.cwd.as_ref()) {
            Some(cwd) => format!("cwd: {}", sanitize_log(&cwd.display().to_string())),
            None => String::new(),
        };
        let line = Line::from(Span::styled(text, Style::default().fg(theme.text_muted)));
        f.render_widget(Paragraph::new(line), area);
    }

    /// Feedback for the last refused action, on the board itself.
    fn draw_status_line(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let Some(message) = self.status() else {
            return;
        };
        let line = Line::from(Span::styled(
            sanitize_log(message),
            Style::default().fg(theme.accent_warning),
        ));
        f.render_widget(Paragraph::new(line), area);
    }

    fn draw_rows(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let scanning = self.scan_id.is_some();
        let capacity = (area.height as usize).saturating_sub(usize::from(scanning));
        self.set_visible_height(capacity);
        self.fit_scroll(capacity);

        let mut lines: Vec<Line> = Vec::new();
        if scanning {
            lines.push(Line::from(Span::styled(
                "Scanning transcripts… rows stream in as each folder is read",
                Style::default().fg(theme.accent_warning),
            )));
        }
        for index in self.scroll_offset..self.visible.len() {
            let needs_header = self.starts_group(index);
            if lines.len() + usize::from(needs_header) + 1 > area.height as usize {
                break;
            }
            if needs_header {
                lines.push(self.group_line(&self.rows[self.visible[index]].repo, theme));
            }
            let row = &self.rows[self.visible[index]];
            lines.push(self.row_line(index, row, theme));
        }
        f.render_widget(Paragraph::new(lines), area);
    }

    /// True when display row `index` opens a project group (the first row,
    /// or the first row whose repo differs from the row above it).
    fn starts_group(&self, index: usize) -> bool {
        index == 0 || self.rows[self.visible[index - 1]].repo != self.rows[self.visible[index]].repo
    }

    /// Lines the rows from the scroll offset through the selected one take,
    /// group headers included.
    fn lines_through_selected(&self) -> usize {
        (self.scroll_offset..=self.selected)
            .map(|index| 1 + usize::from(self.starts_group(index)))
            .sum()
    }

    /// Scroll down until the selected row fits in `capacity` lines. Group
    /// headers take lines, so a row count alone can hide the selection.
    fn fit_scroll(&mut self, capacity: usize) {
        while self.scroll_offset < self.selected && self.lines_through_selected() > capacity {
            self.scroll_offset += 1;
        }
    }

    fn group_line(&self, repo: &str, theme: &Theme) -> Line<'static> {
        let is_current = repo == self.current_repo;
        let (text, color) = if is_current {
            (
                format!("{} · current repo", sanitize_log(repo)),
                theme.accent_success,
            )
        } else {
            (sanitize_log(repo), theme.text_muted)
        };
        Line::from(Span::styled(
            text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ))
    }

    fn row_line(&self, index: usize, row: &FleetRow, theme: &Theme) -> Line<'static> {
        let is_selected = index == self.selected_index();
        let prefix = if is_selected { "> " } else { "  " };
        let base = if is_selected {
            Style::default()
                .fg(theme.accent_success)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text_primary)
        };
        let title = if row.title.is_empty() {
            "(untitled)".to_string()
        } else {
            sanitize_log(&row.title)
        };
        let (badge, badge_color) = kind_badge(row.kind, theme);
        let last_active = match row.last_active {
            Some(at) => relative_time(at, self.now()),
            None => "never started".to_string(),
        };
        let quota = row
            .provider
            .as_deref()
            .and_then(|id| self.quota_badges.get(id));

        let mut spans = vec![
            Span::styled(prefix.to_string(), base),
            Span::styled(format!("{badge:<9}"), Style::default().fg(badge_color)),
            Span::styled(
                format!("{:<14} ", sanitize_log(&row.repo)),
                Style::default().fg(theme.accent_success),
            ),
            Span::styled(title, base),
            Span::styled(
                format!("  {}", sanitize_log(&row.status)),
                Style::default().fg(theme.text_muted),
            ),
            Span::styled(
                format!("  {last_active}"),
                Style::default().fg(theme.text_muted),
            ),
        ];
        if let Some(quota_badge) = quota {
            spans.push(Span::styled(
                format!("  {quota_badge}"),
                Style::default().fg(theme.text_muted),
            ));
        }
        Line::from(spans)
    }

    fn draw_empty_state(
        &self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        headline: &str,
        hint: &str,
    ) {
        let lines = vec![
            Line::from(Span::styled(
                headline.to_string(),
                Style::default().fg(theme.text_primary),
            )),
            Line::from(Span::styled(
                hint.to_string(),
                Style::default().fg(theme.text_muted),
            )),
        ];
        f.render_widget(Paragraph::new(lines), area);
    }
}

fn kind_badge(kind: FleetKind, theme: &Theme) -> (&'static str, ratatui::style::Color) {
    match kind {
        FleetKind::Managed => ("MANAGED", theme.accent_success),
        FleetKind::External => ("EXTERNAL", theme.accent_warning),
        FleetKind::Adopted => ("ADOPTED", theme.text_primary),
    }
}
