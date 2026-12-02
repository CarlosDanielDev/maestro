//! Per-step rendering for the milestone-health wizard (#500).

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Wrap},
};

use crate::milestone_health::types::GraphAnomaly;
use crate::tui::ds::armed::ArmedState;
use crate::tui::screens::milestone_health::MilestoneHealthScreen;
use crate::tui::screens::milestone_health::review_draw::{
    ChangesView, draw_changes, draw_findings,
};
use crate::tui::screens::milestone_health::state::{HealthStep, PatchOutcome};
use crate::tui::screens::sanitize_for_terminal as san;
use crate::tui::theme::Theme;
use crate::tui::widgets::EmptyState;
use std::time::Instant;

const SCREEN_TITLE: &str = "Milestone review";

pub fn draw(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    screen: &MilestoneHealthScreen,
    spinner_tick: usize,
) {
    match &screen.state.step {
        HealthStep::Picker {
            milestones,
            selected,
        } => draw_picker(f, area, theme, milestones, *selected),
        HealthStep::Loading { label, .. } => {
            draw_loading(f, area, theme, SCREEN_TITLE, label, spinner_tick)
        }
        HealthStep::Empty { milestone } => EmptyState::idle(
            SCREEN_TITLE,
            format!(
                "No open issues to review for milestone '{}'.",
                san(&milestone.title)
            ),
            "Press any key to return.",
        )
        .render(f, area, theme),
        HealthStep::Healthy { milestone } => {
            let summary = screen
                .state
                .report
                .as_ref()
                .map(|r| r.summary_line())
                .unwrap_or_default();
            draw_simple_message(
                f,
                area,
                theme,
                &format!(
                    "Milestone '{}' is healthy. No changes needed.",
                    san(&milestone.title)
                ),
                &summary,
            )
        }
        HealthStep::Report { milestone, .. } => draw_findings(
            f,
            area,
            theme,
            milestone,
            screen.state.report.as_ref(),
            screen.scroll,
        ),
        HealthStep::Changes {
            milestone,
            changes,
            cursor,
            armed,
            diff,
            ..
        } => {
            // Findings the patch cannot fix: DoR failures and manual graph fixes.
            let open_findings = screen.state.report.as_ref().map_or(0, |r| {
                r.not_ready_count()
                    + r.anomalies
                        .iter()
                        .filter(|a| matches!(a, GraphAnomaly::CrossMilestoneBlockedBy { .. }))
                        .count()
            });
            let view = ChangesView {
                milestone,
                changes,
                cursor: *cursor,
                armed,
                diff,
                open_findings,
            };
            draw_changes(f, area, theme, &view, screen.scroll)
        }
        HealthStep::Writing { milestone, .. } => draw_loading(
            f,
            area,
            theme,
            SCREEN_TITLE,
            &format!("Updating milestone '{}'…", san(&milestone.title)),
            spinner_tick,
        ),
        HealthStep::Result { milestone, outcome } => {
            draw_result(f, area, theme, milestone, outcome)
        }
        HealthStep::FetchError { message } => draw_simple_message(
            f,
            area,
            theme,
            "Failed to fetch milestones from GitHub.",
            message,
        ),
    }
}

fn draw_picker(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    milestones: &[crate::provider::types::Milestone],
    selected: usize,
) {
    let items: Vec<ListItem> = milestones
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let style = if i == selected {
                Style::default()
                    .fg(theme.selection_fg)
                    .bg(theme.selection_bg)
                    .add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else {
                Style::default()
            };
            let count = format!(" ({} open / {} closed)", m.open_issues, m.closed_issues);
            let line = if i == selected {
                Line::from(vec![
                    Span::styled("  ", style),
                    Span::styled(format!("#{}  ", m.number), style),
                    Span::styled(san(&m.title), style),
                    Span::styled(count, style),
                ])
            } else {
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        format!("#{}  ", m.number),
                        Style::default().fg(theme.accent_info),
                    ),
                    Span::styled(san(&m.title), Style::default().fg(theme.text_primary)),
                    Span::styled(count, Style::default().fg(theme.text_secondary)),
                ])
            };
            ListItem::new(line)
        })
        .collect();

    let block = theme.styled_block("Milestone Review - pick a milestone", false);
    if items.is_empty() {
        let para = Paragraph::new(Span::styled(
            "(no open milestones)",
            Style::default().fg(theme.text_secondary),
        ))
        .block(block);
        f.render_widget(para, area);
    } else {
        let list = List::new(items).block(block);
        f.render_widget(list, area);
    }
}

fn draw_loading(f: &mut Frame, area: Rect, theme: &Theme, title: &str, label: &str, tick: usize) {
    EmptyState::loading(title, label.to_string(), tick).render(f, area, theme);
}

fn draw_simple_message(f: &mut Frame, area: Rect, theme: &Theme, title_msg: &str, hint: &str) {
    let lines = vec![
        Line::from(Span::styled(
            title_msg.to_string(),
            Style::default().fg(theme.text_primary),
        )),
        Line::from(Span::raw("")),
        Line::from(Span::styled(
            hint.to_string(),
            Style::default()
                .fg(theme.text_secondary)
                .add_modifier(Modifier::DIM),
        )),
    ];
    let para = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(theme.styled_block("Milestone Review", false));
    f.render_widget(para, area);
}

fn draw_result(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    milestone: &crate::provider::types::Milestone,
    outcome: &PatchOutcome,
) {
    let (title, lines) = match outcome {
        PatchOutcome::Success => (
            "Updated",
            vec![
                Line::from(Span::styled(
                    "Milestone description updated.",
                    Style::default()
                        .fg(theme.accent_success)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled("Milestone: ", Style::default().fg(theme.text_secondary)),
                    Span::styled(
                        format!("#{} ", milestone.number),
                        Style::default().fg(theme.accent_info),
                    ),
                    Span::styled(
                        san(&milestone.title),
                        Style::default().fg(theme.text_primary),
                    ),
                ]),
            ],
        ),
        PatchOutcome::Stale => (
            "Nothing written",
            vec![
                Line::from(Span::styled(
                    "The description changed on GitHub since the check. Nothing was written.",
                    Style::default()
                        .fg(theme.accent_warning)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    "Press any key, then check the milestone again.",
                    Style::default()
                        .fg(theme.text_secondary)
                        .add_modifier(Modifier::DIM),
                )),
            ],
        ),
        PatchOutcome::Error {
            message, retryable, ..
        } => (
            "Update failed",
            vec![
                Line::from(Span::styled(
                    "Failed to update milestone description.",
                    Style::default()
                        .fg(theme.accent_warning)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    message.clone(),
                    Style::default().fg(theme.text_primary),
                )),
                Line::from(Span::styled(
                    if *retryable {
                        "Press r to review the changes again (your skips are kept), Esc to cancel."
                    } else {
                        "Press Esc to cancel."
                    }
                    .to_string(),
                    Style::default()
                        .fg(theme.text_secondary)
                        .add_modifier(Modifier::DIM),
                )),
            ],
        ),
    };
    let para = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(theme.styled_block(title, false));
    f.render_widget(para, area);
}

/// Footer hints for the current step (#1258).
pub(super) fn footer_hints(step: &HealthStep) -> Vec<(&'static str, &'static str)> {
    let hints: &[(&'static str, &'static str)] = match step {
        HealthStep::Picker { .. } => &[
            ("↑/↓", "select"),
            ("Enter", "review"),
            ("r", "refresh"),
            ("Esc", "back"),
        ],
        HealthStep::Loading { .. } => &[("Esc", "cancel")],
        HealthStep::Empty { .. } | HealthStep::Healthy { .. } => &[("any key", "back")],
        HealthStep::Report { .. } => &[
            ("Enter", "review changes"),
            ("PgUp/PgDn", "scroll"),
            ("Esc", "back"),
        ],
        HealthStep::Changes { armed, .. } if armed.remaining(Instant::now()).is_some() => {
            &[("Enter", "write to GitHub"), ("any key", "disarm")]
        }
        HealthStep::Changes { armed, .. } if matches!(armed.state(), ArmedState::Blocked(_)) => &[
            ("↑/↓", "select"),
            ("Space", "accept/skip"),
            ("PgUp/PgDn", "scroll"),
            ("Esc", "back"),
        ],
        HealthStep::Changes { .. } => &[
            ("↑/↓", "select"),
            ("Space", "accept/skip"),
            ("Enter", "arm write"),
            ("PgUp/PgDn", "scroll"),
            ("Esc", "back"),
        ],
        HealthStep::Writing { .. } => &[("(writing…)", "")],
        HealthStep::Result {
            outcome: PatchOutcome::Error {
                retryable: true, ..
            },
            ..
        } => &[("r", "review again"), ("Esc", "back")],
        HealthStep::Result { .. } => &[("any key", "back")],
        HealthStep::FetchError { .. } => &[("any key", "retry")],
    };
    hints.to_vec()
}
