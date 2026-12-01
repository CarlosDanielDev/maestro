//! Findings and Changes steps of Milestone review (#1283).

use std::time::Instant;

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::milestone_health::report::HealthReport;
use crate::provider::types::Milestone;
use crate::tui::ds::armed::ArmedEnter;
use crate::tui::screens::milestone_health::changes::{Change, write_description};
use crate::tui::screens::milestone_health::diff::DiffLine;
use crate::tui::screens::milestone_health::format::{Severity, anomaly_finding, dor_finding};
use crate::tui::screens::sanitize_for_terminal as san;
use crate::tui::theme::Theme;
use crate::tui::widgets::armed_bar::{ARMED_BAR_HEIGHT, ArmedBar};

fn severity_color(theme: &Theme, s: Severity) -> ratatui::style::Color {
    match s {
        Severity::Blocker => theme.accent_error,
        Severity::Warning => theme.accent_warning,
        Severity::Notice => theme.text_secondary,
    }
}

fn bold(theme: &Theme, text: String) -> Line<'static> {
    Line::from(Span::styled(
        text,
        Style::default()
            .fg(theme.text_primary)
            .add_modifier(Modifier::BOLD),
    ))
}

fn render(f: &mut Frame, area: Rect, theme: &Theme, title: String, lines: Vec<Line>, scroll: u16) {
    let para = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0))
        .block(theme.styled_block(&title, false));
    f.render_widget(para, area);
}

/// Findings grouped ✗ BLOCKERS · ! WARNINGS · ○ NOTICES, each with a fix tag.
pub fn draw_findings(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    milestone: &Milestone,
    report: Option<&HealthReport>,
    scroll: u16,
) {
    let mut lines: Vec<Line> = Vec::new();
    if let Some(report) = report {
        lines.push(bold(theme, report.summary_line()));
        let findings: Vec<_> = report
            .anomalies
            .iter()
            .map(anomaly_finding)
            .chain(report.dor.iter().filter_map(dor_finding))
            .collect();
        for severity in Severity::ALL {
            let group: Vec<_> = findings.iter().filter(|(s, ..)| *s == severity).collect();
            if group.is_empty() {
                continue;
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                severity.heading(),
                Style::default()
                    .fg(severity_color(theme, severity))
                    .add_modifier(Modifier::BOLD),
            )));
            for (_, text, fix) in group {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("  {} ", severity.glyph()),
                        Style::default().fg(severity_color(theme, severity)),
                    ),
                    Span::styled(san(text), Style::default().fg(theme.text_primary)),
                    Span::styled(format!("  {fix}"), Style::default().fg(theme.accent_info)),
                ]));
            }
        }
        let passed = report.dor.iter().filter(|r| r.passed()).count();
        if passed > 0 {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("✓ {passed} issues pass DoR"),
                Style::default().fg(theme.accent_success),
            )));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Fix: ✓ patch fixes · ◐ patch lists · ✎ edit the issue on GitHub · · manual",
            Style::default().fg(theme.text_muted),
        )));
    }
    let title = format!("Milestone review · {} · Findings", san(&milestone.title));
    render(f, area, theme, title, lines, scroll);
}

pub struct ChangesView<'a> {
    pub milestone: &'a Milestone,
    pub changes: &'a [Change],
    pub cursor: usize,
    pub armed: &'a ArmedEnter,
    pub diff: &'a [DiffLine],
    /// Findings the patch cannot fix (DoR, cross-milestone).
    pub open_findings: usize,
}

/// One row per change, the before / after diff, and the `ArmedBar` below.
pub fn draw_changes(f: &mut Frame, area: Rect, theme: &Theme, v: &ChangesView, scroll: u16) {
    let [area, bar] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(ARMED_BAR_HEIGHT)]).areas(area);
    let what = write_description(v.milestone.number, v.changes);
    ArmedBar::new(v.armed, &what, Instant::now()).render(f, bar, theme);
    let mut lines: Vec<Line> = Vec::new();
    for (i, c) in v.changes.iter().enumerate() {
        let mark = match (c.locked(), c.accepted) {
            (true, _) => "[■]",
            (false, true) => "[✓]",
            (false, false) => "[ ]",
        };
        let gutter = if i == v.cursor { "▌" } else { " " };
        let text_style = if c.accepted {
            Style::default().fg(theme.text_primary)
        } else {
            Style::default()
                .fg(theme.text_secondary)
                .add_modifier(Modifier::DIM)
        };
        let tail = match (c.locked(), c.accepted) {
            (true, _) => "  always",
            (false, false) => "  skipped · stays as is",
            _ => "",
        };
        lines.push(Line::from(vec![
            Span::styled(gutter, Style::default().fg(theme.accent_info)),
            Span::styled(format!("{mark} "), Style::default().fg(theme.accent_info)),
            Span::styled(san(&c.label), text_style),
            Span::styled(tail, Style::default().fg(theme.text_muted)),
        ]));
    }
    if v.open_findings > 0 {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!(
                "Not in this patch: {} findings stay open (fix them on the issues)",
                v.open_findings
            ),
            Style::default().fg(theme.text_secondary),
        )));
    }
    lines.push(Line::from(""));
    lines.push(bold(theme, "Before / After".to_string()));
    for d in v.diff {
        let (prefix, text, color) = match d {
            DiffLine::Same(s) => ("  ", s, theme.text_secondary),
            DiffLine::Removed(s) => ("- ", s, theme.accent_warning),
            DiffLine::Added(s) => ("+ ", s, theme.accent_success),
        };
        lines.push(Line::from(Span::styled(
            format!("{prefix}{}", san(text)),
            Style::default().fg(color),
        )));
    }
    let title = format!("Milestone review · {} · Changes", san(&v.milestone.title));
    render(f, area, theme, title, lines, scroll);
}
