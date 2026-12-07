use super::types::{Suggestion, SuggestionKind};
use super::{HomeScreen, QUICK_ACTIONS};
use crate::tui::icons::{self, IconId};
use crate::tui::screens::ScreenAction;
use crate::tui::screens::landing::draw::ellipsize;
use crate::tui::screens::wrap::scroll_offset_for_cursor;
use crate::tui::theme::Theme;
use crate::tui::widgets::stats_bar::{StatsBar, StatsBarData};
use crate::tui::widgets::{EmptyState, focused_selection_style};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

impl HomeScreen {
    pub(super) fn draw_impl(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let warning_height = if self.warnings.is_empty() {
            0
        } else {
            (self.warnings.len() as u16 + 2).min(6)
        };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),              // stats bar
                Constraint::Length(warning_height), // warnings (0 if none)
                Constraint::Min(8),                 // quick actions + recent sessions
            ])
            .split(area);

        let stats_data = StatsBarData {
            loaded: self.stats.loaded,
            repo: self.project_info.repo.clone(),
            branch: self.project_info.branch.clone(),
            username: self.project_info.username.clone(),
            issues_open: self.stats.issues_open,
            issues_closed: self.stats.issues_closed,
            milestone_title: self
                .stats
                .milestone_active
                .as_ref()
                .map(|m| m.title.clone()),
            milestone_closed: self
                .stats
                .milestone_active
                .as_ref()
                .map(|m| m.closed)
                .unwrap_or(0),
            milestone_total: self
                .stats
                .milestone_active
                .as_ref()
                .map(|m| m.total)
                .unwrap_or(0),
            sessions_active: self.stats.sessions_active,
            sessions_total: self.stats.sessions_total,
            minimax_forced_count: if self.stats.minimax_forced_count > 0 {
                Some(self.stats.minimax_forced_count)
            } else {
                None
            },
        };
        self.sync_stats_bar_marquee(&stats_data);
        StatsBar::new(stats_data, theme).render_with_marquee(
            chunks[0],
            f.buffer_mut(),
            &mut self.stats_bar_marquee,
        );

        if !self.warnings.is_empty() {
            self.draw_warnings(f, chunks[1], theme);
        }

        let bottom = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30),
                Constraint::Percentage(35),
                Constraint::Percentage(35),
            ])
            .split(chunks[2]);

        self.draw_quick_actions(f, bottom[0], theme);
        self.draw_suggestions(f, bottom[1], theme);
        self.draw_recent_sessions(f, bottom[2], theme);
    }

    pub fn start_loading_suggestions(&mut self) {
        self.loading_suggestions = true;
    }

    pub fn set_suggestions(&mut self, suggestions: Vec<Suggestion>) {
        self.suggestions = suggestions;
        self.selected_suggestion = 0;
        self.loading_suggestions = false;
    }

    #[allow(dead_code)] // Reason: tick for animation/refresh — to be wired into event loop
    #[allow(clippy::needless_pass_by_ref_mut)] // Reason: &mut reserved for future animation state mutations
    pub fn tick(&mut self) {
        // No-op for now; could refresh recent sessions
    }

    pub(super) fn execute_selected_action(&self) -> ScreenAction {
        super::QUICK_ACTIONS
            .get(self.selected_action)
            .map(|(_, _, action)| (*action).into())
            .unwrap_or(ScreenAction::None)
    }

    fn draw_warnings(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = theme
            .styled_block("Warnings", false)
            .border_style(Style::default().fg(theme.accent_warning));

        let lines: Vec<Line> = self
            .warnings
            .iter()
            .map(|w| {
                Line::from(vec![
                    Span::styled("  ! ", Style::default().fg(theme.accent_warning)),
                    Span::styled(w.as_str(), Style::default().fg(theme.text_primary)),
                ])
            })
            .collect();

        let para = Paragraph::new(lines).block(block);
        f.render_widget(para, area);
    }

    pub(super) fn draw_quick_actions(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let is_focused = self.is_quick_actions_focused();
        let mut block = theme.styled_block("Quick Actions", is_focused);

        let selected_style = Style::default()
            .fg(theme.selection_fg)
            .bg(theme.selection_bg)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED);

        let inner = block.inner(area);
        let inner_width = inner.width as usize;
        // Scroll so the selected row is always drawn (#1396): Enter runs
        // `selected_action`, so it must never sit below the panel.
        let visible = inner.height as usize;
        let offset = scroll_offset_for_cursor(self.selected_action, visible);
        let above = offset;
        let below = QUICK_ACTIONS.len().saturating_sub(offset + visible);
        let muted = Style::default().fg(theme.text_muted);
        if above > 0 {
            block = block.title_bottom(
                Line::from(Span::styled(format!(" ↑ {above} more "), muted)).left_aligned(),
            );
        }
        if below > 0 {
            block = block.title_bottom(
                Line::from(Span::styled(format!(" ↓ {below} more "), muted)).right_aligned(),
            );
        }
        let mut lines = Vec::new();
        for (idx, (label, key, _)) in QUICK_ACTIONS.iter().enumerate().skip(offset).take(visible) {
            let is_selected = is_focused && idx == self.selected_action;
            let style = if is_selected {
                selected_style
            } else {
                Style::default().fg(theme.text_primary)
            };
            let key_style = if is_selected {
                selected_style
            } else {
                Style::default().fg(theme.text_secondary)
            };
            let prefix = format!("  [{}]  ", key);
            let label = ellipsize(label, inner_width.saturating_sub(prefix.width()));
            lines.push(Line::from(vec![
                Span::styled(prefix, key_style),
                Span::styled(label, style),
            ]));
        }

        let para = Paragraph::new(lines).block(block);
        f.render_widget(para, area);
    }

    fn draw_suggestions(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let is_focused = self.is_suggestions_focused();
        let block = theme.styled_block("Suggestions", is_focused);

        if self.loading_suggestions {
            let para = Paragraph::new("  Loading...")
                .style(Style::default().fg(theme.accent_warning))
                .block(block);
            f.render_widget(para, area);
            return;
        }

        if self.suggestions.is_empty() {
            let para = Paragraph::new("  No suggestions — everything looks good!")
                .style(Style::default().fg(theme.text_secondary))
                .block(block);
            f.render_widget(para, area);
            return;
        }

        if self.suggestions.len() == 1
            && matches!(self.suggestions[0].kind, SuggestionKind::IdleSessions)
        {
            EmptyState::idle(
                "Suggestions",
                "No sessions running.",
                format!("Press [{}] to start.", super::RUN_PROMPT_KEY),
            )
            .render(f, area, theme);
            return;
        }

        let inner_width = block.inner(area).width;
        let mut lines = Vec::new();
        for (idx, suggestion) in self.suggestions.iter().enumerate() {
            let is_selected = is_focused && idx == self.selected_suggestion;
            let icon = match &suggestion.kind {
                SuggestionKind::ReadyIssues { .. } => icons::get(IconId::IssueOpened),
                SuggestionKind::MilestoneProgress { .. } => icons::get(IconId::Milestone),
                SuggestionKind::IdleSessions => icons::get(IconId::Pause),
                SuggestionKind::FailedIssues { .. } => icons::get(IconId::XCircle),
            };
            let color = match &suggestion.kind {
                SuggestionKind::ReadyIssues { .. } => theme.accent_success,
                SuggestionKind::MilestoneProgress { .. } => theme.accent_info,
                SuggestionKind::IdleSessions => theme.accent_warning,
                SuggestionKind::FailedIssues { .. } => theme.accent_error,
            };
            let style = if is_selected {
                focused_selection_style(theme)
            } else {
                Style::default().fg(theme.text_primary)
            };
            let icon_style = if is_selected {
                focused_selection_style(theme)
            } else {
                Style::default().fg(color)
            };
            let prefix = format!("  {} ", icon);
            let mut message = suggestion.message.clone();
            if is_selected {
                let row_width = prefix.width() + message.width();
                let trailing = inner_width.saturating_sub(row_width as u16) as usize;
                if trailing > 0 {
                    message.push_str(&" ".repeat(trailing));
                }
            }
            lines.push(Line::from(vec![
                Span::styled(prefix, icon_style),
                Span::styled(message, style),
            ]));
        }

        let para = Paragraph::new(lines).block(block);
        f.render_widget(para, area);
    }

    fn draw_recent_sessions(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = theme.styled_block("Recent Activity", false);

        if self.recent_sessions.is_empty() {
            EmptyState::idle(
                "Recent Activity",
                "No recent sessions.",
                format!("Press [{}] to launch one.", super::RUN_PROMPT_KEY),
            )
            .render(f, area, theme);
            return;
        }

        let lines: Vec<Line> = self
            .recent_sessions
            .iter()
            .map(|s| {
                let status_style = match s.status.as_str() {
                    "completed" => Style::default().fg(theme.accent_success),
                    "running" => Style::default().fg(theme.accent_warning),
                    "errored" => Style::default().fg(theme.accent_error),
                    _ => Style::default().fg(theme.text_secondary),
                };
                let symbol = match s.status.as_str() {
                    "completed" => icons::get(IconId::CheckCircle),
                    "running" => icons::get(IconId::Play),
                    "errored" => icons::get(IconId::XCircle),
                    _ => icons::get(IconId::Hourglass),
                };
                Line::from(vec![
                    Span::styled(format!("  {} ", symbol), status_style),
                    Span::styled(
                        format!("#{}", s.issue_number),
                        Style::default().fg(theme.accent_identifier),
                    ),
                    Span::raw(" "),
                    Span::styled(&s.title, Style::default().fg(theme.text_primary)),
                    Span::styled(
                        format!("  ${:.2}", s.cost_usd),
                        Style::default().fg(theme.text_secondary),
                    ),
                ])
            })
            .collect();

        let para = Paragraph::new(lines).block(block);
        f.render_widget(para, area);
    }
}
