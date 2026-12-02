//! Quota windows panel of the Cost view (§02.14, #1497). It reads the windows
//! the quota refresh already holds (`Usage::quota_windows`) and never fetches
//! while drawing. Missing data is shown as missing, never as 0%.
//!
//! Regular and Wide: one row per window with a bar. Compact (under 100
//! columns): one line per provider, the three windows inline.

use chrono::{DateTime, Duration, Utc};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::agent_provider::quota::alert::sanitize_provider_id;
use crate::agent_provider::quota::badge::{format_resets_in, pace_glyph};
use crate::agent_provider::quota::pacing::{self, classify};
use crate::agent_provider::quota::types::{ProviderWindows, QuotaWindow};
use crate::tui::ds::gauge::{bar, gauge_level};
use crate::tui::ds::panel::{Focus, panel};
use crate::tui::theme::Theme;

/// Per configured provider, its windows (`None` when nothing was reported).
pub type Providers = [(String, Option<ProviderWindows>)];

const BAR_WIDTH: usize = 8;
const WINDOW_LABELS: [&str; 3] = ["5-hour", "7-day", "Sonnet 7d"];
const SHORT_LABELS: [&str; 3] = ["5h", "7d", "S7d"];

/// Rows the panel needs. Compact is a borderless strip, one line per provider.
pub fn height(providers: Option<&Providers>, compact: bool) -> u16 {
    match (providers, compact) {
        (_, true) => providers.map_or(1, |list| list.len().max(1)) as u16,
        (None, false) => 4,
        (Some([]), false) => 3,
        (Some(list), false) => 2 + 4 * list.len() as u16,
    }
}

pub fn draw(
    f: &mut Frame,
    area: Rect,
    providers: Option<&Providers>,
    now: DateTime<Utc>,
    theme: &Theme,
    nerd_font: bool,
    compact: bool,
) {
    let muted = Style::new().fg(theme.text_muted);
    if compact {
        let lines: Vec<Line<'static>> = match providers {
            None => vec![Line::from(Span::styled(
                " Quota off · set [quota] enabled = true",
                muted,
            ))],
            Some([]) => vec![Line::from(Span::styled(" Quota · no quota data", muted))],
            Some(list) => list
                .iter()
                .map(|(id, w)| compact_line(id, w.as_ref(), now, theme))
                .collect(),
        };
        f.render_widget(Paragraph::new(lines), area);
        return;
    }
    let stale = providers.is_some_and(|list| {
        list.iter()
            .any(|(_, w)| w.as_ref().is_some_and(|w| w.stale))
    });
    let title = if stale {
        "Quota windows · stale"
    } else {
        "Quota windows"
    };
    let block = panel(title, Focus::Inactive, theme);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let lines: Vec<Line<'static>> = match providers {
        None => vec![
            Line::from(Span::styled(" Quota is off.", muted)),
            Line::from(Span::styled(
                " Set [quota] enabled = true to measure.",
                muted,
            )),
        ],
        Some([]) => vec![Line::from(Span::styled(" No quota data.", muted))],
        Some(list) => list
            .iter()
            .flat_map(|(id, w)| provider_lines(id, w.as_ref(), now, theme, nerd_font))
            .collect(),
    };
    f.render_widget(Paragraph::new(lines), inner);
}

/// The windows in panel order, with their pacing length.
fn windows_of(w: &ProviderWindows) -> [(Option<&QuotaWindow>, Duration); 3] {
    [
        (w.five_hour.as_ref(), pacing::FIVE_HOUR),
        (w.seven_day.as_ref(), pacing::SEVEN_DAY),
        (w.seven_day_sonnet.as_ref(), pacing::SEVEN_DAY),
    ]
}

fn compact_line(
    id: &str,
    windows: Option<&ProviderWindows>,
    now: DateTime<Utc>,
    theme: &Theme,
) -> Line<'static> {
    let name = sanitize_provider_id(id);
    let text = Style::new()
        .fg(theme.text_primary)
        .add_modifier(Modifier::BOLD);
    let muted = Style::new().fg(theme.text_muted);
    let Some(w) = windows else {
        return Line::from(vec![
            Span::styled(format!(" Quota {name}"), text),
            Span::styled(" · not measured", muted),
        ]);
    };
    let style = if w.stale { muted } else { text };
    let mut spans = vec![Span::styled(format!(" Quota {name}"), text)];
    for (label, (window, length)) in SHORT_LABELS.iter().zip(windows_of(w)) {
        let value = match window {
            Some(win) => format!(
                "{:.0}% ↻{} {}",
                win.utilization_pct,
                format_resets_in(win.resets_at - now),
                pace_glyph(classify(win, length, now)),
            ),
            None => "—".to_string(),
        };
        spans.push(Span::styled(format!(" · {label} {value}"), style));
    }
    if w.stale {
        spans.push(Span::styled(" · stale", muted));
    }
    Line::from(spans)
}

fn provider_lines(
    id: &str,
    windows: Option<&ProviderWindows>,
    now: DateTime<Utc>,
    theme: &Theme,
    nerd_font: bool,
) -> Vec<Line<'static>> {
    let name = sanitize_provider_id(id);
    let text = Style::new()
        .fg(theme.text_primary)
        .add_modifier(Modifier::BOLD);
    let muted = Style::new().fg(theme.text_muted);
    let Some(w) = windows else {
        let mut lines = vec![Line::from(vec![
            Span::styled(format!(" {name}"), text),
            Span::styled(" · not measured", muted),
        ])];
        lines.extend(WINDOW_LABELS.iter().map(|label| missing_line(label, muted)));
        return lines;
    };
    let mut lines = vec![Line::from(Span::styled(format!(" {name}"), text))];
    for (label, (window, length)) in WINDOW_LABELS.iter().zip(windows_of(w)) {
        lines.push(match window {
            Some(window) => window_line(label, window, length, w.stale, now, theme, nerd_font),
            None => missing_line(label, muted),
        });
    }
    lines
}

fn missing_line(label: &str, muted: Style) -> Line<'static> {
    Line::from(Span::styled(format!("   {label:<10}not reported"), muted))
}

/// `   5-hour   ▓▓▓░░░░░  40% ↻2h30m  →`: a used/limit bar on the shared
/// gauge thresholds, the percent, the reset countdown and the pace glyph.
/// A stale window is drawn muted, all in one colour.
fn window_line(
    label: &str,
    window: &QuotaWindow,
    length: Duration,
    stale: bool,
    now: DateTime<Utc>,
    theme: &Theme,
    nerd_font: bool,
) -> Line<'static> {
    let ratio = window.utilization_pct / 100.0;
    let style = if stale {
        Style::new().fg(theme.text_muted)
    } else {
        gauge_level(ratio).style(theme)
    };
    let (full, empty) = bar(ratio, BAR_WIDTH, nerd_font);
    let glyph = pace_glyph(classify(window, length, now));
    let resets = format_resets_in(window.resets_at - now);
    Line::from(vec![
        Span::styled(format!("   {label:<10}"), Style::new().fg(theme.text_muted)),
        Span::styled(full, style),
        Span::styled(empty, Style::new().fg(theme.text_muted)),
        Span::styled(
            format!(" {:>3.0}% ↻{resets:<7}{glyph}", window.utilization_pct),
            style,
        ),
    ])
}
