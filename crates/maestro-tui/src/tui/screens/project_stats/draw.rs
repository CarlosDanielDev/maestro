use super::draw_helpers::{
    metric_spans, progress_bar, render_unavailable, risk_span, titled, truncate_label,
};
use super::{ProjectStatsScreen, Section, risk_of};
use crate::tui::ds::fit::ellipsize_line;
use crate::tui::theme::Theme;
use crate::tui::widgets::EmptyState;
use chrono::Utc;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

impl ProjectStatsScreen {
    pub(super) fn draw_impl(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Length(6),
                Constraint::Length(self.milestones_height()),
                Constraint::Min(3),
            ])
            .split(area);

        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Project Stats",
                Style::default()
                    .fg(theme.title_accent)
                    .add_modifier(Modifier::BOLD),
            )))
            .alignment(Alignment::Center),
            chunks[0],
        );

        self.draw_overview(f, chunks[1], theme);
        self.draw_milestones(f, chunks[2], theme);
        self.draw_recent(f, chunks[3], theme);
    }

    fn milestones_height(&self) -> u16 {
        let body = match &self.milestones {
            Section::Ready { value, .. } => value.len() as u16,
            _ => 1,
        };
        body.saturating_add(2).clamp(4, 12)
    }

    fn draw_overview(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
            .split(area);

        self.draw_issues(f, chunks[0], theme);
        self.draw_sessions(f, chunks[1], theme);
    }

    fn draw_milestones(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let now = Utc::now();
        let title = titled("Milestones", &self.milestones, now);
        let block = theme.styled_block(&title, false);
        let inner = block.inner(area);
        f.render_widget(block, area);

        let milestones = match &self.milestones {
            Section::Ready { value, .. } => value,
            other => {
                render_unavailable(f, inner, other, "Fetching milestones from GitHub…", theme);
                return;
            }
        };

        if milestones.is_empty() {
            f.render_widget(
                Paragraph::new(Span::styled(
                    "No open milestones.",
                    Style::default().fg(theme.text_secondary),
                ))
                .alignment(Alignment::Center),
                inner,
            );
            return;
        }

        let width = inner.width as usize;
        let rows: Vec<Line> = milestones
            .iter()
            .take(inner.height as usize)
            .map(|ms| {
                let percent = ms.percent();
                let color = theme.milestone_gauge_color(percent as f64);
                let due = ms
                    .due_on
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| "—".to_string());
                let line = Line::from(vec![
                    risk_span(risk_of(ms, now), theme),
                    Span::raw("  "),
                    Span::styled(
                        format!("{:<18}", truncate_label(&ms.title, 18)),
                        Style::default()
                            .fg(theme.text_primary)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{:>3}% ", percent),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    progress_bar(ms.ratio(), 14, color),
                    Span::raw("  "),
                    Span::styled(due, Style::default().fg(theme.text_secondary)),
                    Span::raw("  "),
                    Span::styled(
                        format!("{}/{} closed", ms.closed, ms.total),
                        Style::default().fg(theme.text_secondary),
                    ),
                ]);
                ellipsize_line(line, width)
            })
            .collect();

        f.render_widget(Paragraph::new(rows), inner);
    }

    fn draw_issues(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let now = Utc::now();
        let title = titled("Issues", &self.issues, now);
        let block = theme.styled_block(&title, false);
        let inner = block.inner(area);
        let i = match &self.issues {
            Section::Ready { value, .. } => value,
            other => {
                f.render_widget(block, area);
                render_unavailable(f, inner, other, "Fetching issues from GitHub…", theme);
                return;
            }
        };
        let total_tracked = i.open + i.closed;
        let closed_rate = if total_tracked == 0 {
            0.0
        } else {
            i.closed as f64 / total_tracked as f64 * 100.0
        };

        let mut backlog = vec![Span::styled(
            "Backlog   ",
            Style::default()
                .fg(theme.text_primary)
                .add_modifier(Modifier::BOLD),
        )];
        backlog.extend(metric_spans("open", i.open, theme.accent_warning, theme));
        backlog.push(Span::raw("   "));
        backlog.extend(metric_spans(
            "closed",
            i.closed,
            theme.accent_success,
            theme,
        ));
        backlog.push(Span::raw("   "));
        backlog.push(Span::styled(
            format!("{closed_rate:.0}% closed"),
            Style::default().fg(if closed_rate >= 80.0 {
                theme.accent_success
            } else if closed_rate > 0.0 {
                theme.accent_warning
            } else {
                theme.text_muted
            }),
        ));

        let mut maestro = vec![Span::styled(
            "Maestro   ",
            Style::default()
                .fg(theme.text_primary)
                .add_modifier(Modifier::BOLD),
        )];
        maestro.extend(metric_spans("ready", i.ready, theme.accent_info, theme));
        maestro.push(Span::raw("   "));
        maestro.extend(metric_spans("done", i.done, theme.accent_success, theme));
        maestro.push(Span::raw("   "));
        maestro.extend(metric_spans("failed", i.failed, theme.accent_error, theme));

        let width = inner.width as usize;
        let lines = vec![
            ellipsize_line(Line::from(backlog), width),
            ellipsize_line(Line::from(maestro), width),
        ];

        f.render_widget(Paragraph::new(lines).block(block), area);
    }

    fn draw_sessions(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let now = Utc::now();
        let title = titled("Sessions", &self.local, now);
        let block = theme.styled_block(&title, false);
        let inner = block.inner(area);
        let m = match &self.local {
            Section::Ready { value, .. } => &value.sessions,
            other => {
                f.render_widget(block, area);
                render_unavailable(f, inner, other, "Reading local sessions…", theme);
                return;
            }
        };
        let success_rate = m.success_rate() * 100.0;
        let success_color = if success_rate >= 80.0 {
            theme.accent_success
        } else if success_rate > 0.0 {
            theme.accent_warning
        } else {
            theme.text_muted
        };

        let mut runs = vec![Span::styled(
            "Runs      ",
            Style::default()
                .fg(theme.text_primary)
                .add_modifier(Modifier::BOLD),
        )];
        runs.extend(metric_spans(
            "total",
            m.total_sessions,
            theme.text_primary,
            theme,
        ));
        runs.push(Span::raw("   "));
        runs.extend(metric_spans(
            "complete",
            m.completed_sessions,
            theme.accent_success,
            theme,
        ));
        runs.push(Span::raw("   "));
        runs.push(Span::styled(
            format!("{success_rate:.0}% success"),
            Style::default().fg(success_color),
        ));

        let spend = vec![
            Span::styled(
                "Spend     ",
                Style::default()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("${:.4}", m.total_cost_usd),
                Style::default()
                    .fg(theme.accent_warning)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("   "),
            Span::styled("tokens ", Style::default().fg(theme.text_secondary)),
            Span::styled(
                format!(
                    "{} in / {} out",
                    m.total_input_tokens, m.total_output_tokens
                ),
                Style::default().fg(theme.accent_info),
            ),
        ];

        let width = inner.width as usize;
        let lines = vec![
            ellipsize_line(Line::from(runs), width),
            ellipsize_line(Line::from(spend), width),
        ];

        f.render_widget(Paragraph::new(lines).block(block), area);
    }

    fn draw_recent(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let title = titled("Recent activity", &self.local, Utc::now());
        let block = theme.styled_block(&title, false);
        let inner = block.inner(area);
        let recent = match &self.local {
            Section::Ready { value, .. } => &value.recent_activity,
            other => {
                f.render_widget(block, area);
                render_unavailable(f, inner, other, "Reading local sessions…", theme);
                return;
            }
        };

        if recent.is_empty() {
            EmptyState::idle(
                "Recent activity",
                "No recent sessions.",
                "Press [r] to launch one.",
            )
            .render(f, area, theme);
            return;
        }

        f.render_widget(block, area);
        let visible_height = inner.height as usize;
        let rows: Vec<Line> = recent
            .iter()
            .skip(self.scroll_offset)
            .take(visible_height)
            .map(|r| {
                let issue = r
                    .issue_number
                    .map(|n| format!("#{:<5}", n))
                    .unwrap_or_else(|| "      ".to_string());
                Line::from(vec![
                    Span::styled(issue, Style::default().fg(theme.accent_identifier)),
                    Span::styled(
                        format!("{:<32}", truncate_label(&r.label, 32)),
                        Style::default().fg(theme.text_primary),
                    ),
                    Span::styled(
                        format!("{:<10}", truncate_label(&r.status, 10)),
                        Style::default().fg(theme.accent_success),
                    ),
                    Span::styled(
                        format!("${:<7.4}", r.cost_usd),
                        Style::default().fg(theme.accent_warning),
                    ),
                    Span::styled(r.elapsed.clone(), Style::default().fg(theme.text_secondary)),
                ])
            })
            .collect();
        f.render_widget(Paragraph::new(rows), inner);
    }
}
