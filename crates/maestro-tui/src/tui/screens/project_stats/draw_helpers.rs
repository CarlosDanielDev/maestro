use super::{MilestoneRisk, Section, age_label};
use crate::tui::ds::fit::ellipsize_line;
use crate::tui::screens::sanitize_for_terminal;
use crate::tui::theme::Theme;
use chrono::Utc;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

/// Panel title with the age of cached data, e.g. `Issues · 3m ago`.
pub(super) fn titled<T>(name: &str, section: &Section<T>, now: chrono::DateTime<Utc>) -> String {
    match section {
        Section::Ready { fetched_at, .. } => format!("{name} · {}", age_label(*fetched_at, now)),
        _ => name.to_string(),
    }
}

/// Failure reason as one clean terminal row. The text comes from GitHub or
/// git, so escape bytes and newlines are removed before it is drawn.
pub(super) fn failed_reason_text(reason: &str) -> String {
    sanitize_for_terminal(reason).replace('\n', " ")
}

/// Body for a section with no value yet: a skeleton line while loading, or
/// the reason and how to retry when it failed. Never a fake zero.
pub(super) fn render_unavailable<T>(
    f: &mut Frame,
    area: Rect,
    section: &Section<T>,
    loading: &str,
    theme: &Theme,
) {
    let width = area.width as usize;
    let lines = match section {
        Section::Failed { reason } => vec![
            Line::from(Span::styled(
                format!("Failed: {}", failed_reason_text(reason)),
                Style::default().fg(theme.accent_error),
            )),
            Line::from(Span::styled(
                "Reopen this tab to retry.",
                Style::default().fg(theme.text_muted),
            )),
        ],
        _ => vec![Line::from(Span::styled(
            loading.to_string(),
            Style::default().fg(theme.text_muted),
        ))],
    };
    let lines: Vec<Line> = lines
        .into_iter()
        .map(|l| ellipsize_line(l, width))
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

pub(super) fn risk_span<'a>(risk: MilestoneRisk, theme: &Theme) -> Span<'a> {
    let (text, color) = match risk {
        MilestoneRisk::AtRisk => ("! at risk", theme.accent_error),
        MilestoneRisk::OnTrack => ("✓ on track", theme.accent_success),
        MilestoneRisk::NoDue => ("○ no due", theme.text_muted),
    };
    Span::styled(
        format!("{text:<10}"),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )
}

pub(super) fn progress_bar<'a>(ratio: f64, width: usize, color: Color) -> Span<'a> {
    let clamped = ratio.clamp(0.0, 1.0);
    let filled = (clamped * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    Span::styled(
        format!("[{}{}]", "█".repeat(filled), "░".repeat(empty)),
        Style::default().fg(color),
    )
}

pub(super) fn metric_spans<'a>(
    label: &'a str,
    value: impl std::fmt::Display,
    value_color: Color,
    theme: &Theme,
) -> Vec<Span<'a>> {
    vec![
        Span::styled(label, Style::default().fg(theme.text_secondary)),
        Span::raw(" "),
        Span::styled(
            value.to_string(),
            Style::default()
                .fg(value_color)
                .add_modifier(Modifier::BOLD),
        ),
    ]
}

pub(super) fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
