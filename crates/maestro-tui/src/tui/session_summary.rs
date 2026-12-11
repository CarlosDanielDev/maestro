use crate::session::cost_total::total_cost_display;
use crate::tui::agent_badge::agent_label;
use crate::tui::app::types::{CompletionSummaryData, SessionSummaryState};
use crate::tui::icons::{self, IconId};
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

/// One Run summary screen for both the end-of-run path and the `S` key.
/// `footer` is the key line the caller wants shown; the keys depend on
/// the mode that opened the screen. `interactive` is true only when keys
/// move the selection and expand rows (the `S` screen). When false, no
/// selection marker or expand icon is drawn.
pub fn draw_session_summary(
    f: &mut Frame,
    summary: &CompletionSummaryData,
    state: Option<&SessionSummaryState>,
    area: Rect,
    theme: &Theme,
    footer: Vec<Span<'static>>,
    interactive: bool,
) {
    let scroll_offset = state.map(|s| s.scroll_offset).unwrap_or(0);
    let selected_index = state.map(|s| s.selected_index).unwrap_or(0);
    let expanded = state.map(|s| &s.expanded);

    let title = format!(
        "Run summary ({})",
        session_count_label(summary.session_count)
    );
    let block = theme
        .styled_block(&title, true)
        .border_style(Style::default().fg(theme.border_active));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![
        Span::styled(
            format!("Total Cost: {}", summary_total_cost(summary)),
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            session_count_label(summary.session_count),
            Style::default().fg(theme.text_secondary),
        ),
    ]));
    lines.push(Line::raw(""));

    for (i, sl) in summary.sessions.iter().enumerate() {
        let status_color = theme.status_color(sl.status);
        let is_expanded = expanded
            .map(|e| e.contains(&sl.session_id))
            .unwrap_or(false);
        let is_selected = i == selected_index;

        let mut row = Vec::new();
        if interactive {
            let expand_marker = if is_expanded {
                icons::get(IconId::Collapse)
            } else {
                icons::get(IconId::Expand)
            };
            let select_marker = if is_selected { ">" } else { " " };
            row.push(Span::styled(
                format!("{}{} ", select_marker, expand_marker),
                Style::default().fg(if is_selected {
                    theme.border_active
                } else {
                    theme.text_muted
                }),
            ));
        }
        row.extend([
            Span::styled(
                format!("{} {} ", sl.status.symbol(), sl.status.label()),
                Style::default()
                    .fg(status_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(sl.label.clone(), Style::default().fg(theme.text_primary)),
            Span::raw("  "),
            Span::styled(
                total_cost_display(sl.cost_usd, usize::from(sl.cost_unknown)),
                Style::default().fg(theme.accent_warning),
            ),
            Span::raw("  "),
            Span::styled(
                sl.elapsed.clone(),
                Style::default().fg(theme.text_secondary),
            ),
            Span::raw("  "),
            Span::styled(
                format!("agent:{}", agent_label(sl.agent_id.as_deref())),
                Style::default().fg(theme.agent_color(sl.agent_id.as_deref())),
            ),
        ]);
        lines.push(Line::from(row));

        // Completion path: no key expands a row, so the PR link is one
        // line under the row. The `S` screen keeps it in the expanded block.
        if !interactive && !is_expanded && !sl.pr_link.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("   PR: {}", sl.pr_link),
                Style::default().fg(theme.accent_info),
            )));
        }

        if is_expanded {
            if !sl.model.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("   Model: {}", sl.model),
                    Style::default().fg(theme.text_secondary),
                )));
            }
            lines.push(Line::from(Span::styled(
                format!("   Agent: {}", agent_label(sl.agent_id.as_deref())),
                Style::default().fg(theme.agent_color(sl.agent_id.as_deref())),
            )));
            if !sl.pr_link.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("   PR: {}", sl.pr_link),
                    Style::default().fg(theme.accent_info),
                )));
            }
            if !sl.error_summary.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("   Error: {}", sl.error_summary),
                    Style::default().fg(theme.accent_error),
                )));
            }
            for gf in &sl.gate_failures {
                lines.push(Line::from(Span::styled(
                    format!("   Gate [{}]: {}", gf.gate, gf.message),
                    Style::default().fg(theme.accent_error),
                )));
            }
            if let Some(wt) = sl.worktree_path.as_ref() {
                lines.push(Line::from(Span::styled(
                    format!("   Worktree retained: {}", wt.display()),
                    Style::default().fg(theme.accent_warning),
                )));
            }
            lines.push(Line::raw(""));
        }
    }

    lines.extend(suggestion_lines(summary, theme));

    lines.push(Line::raw(""));
    lines.push(Line::from(footer));

    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .scroll((scroll_offset, 0));
    f.render_widget(paragraph, inner);
}

/// `$1.23`, `$?` or `$1.23 + $?` when some line is unpriced (#1755).
fn summary_total_cost(summary: &CompletionSummaryData) -> String {
    let unpriced = summary.sessions.iter().filter(|s| s.cost_unknown).count();
    total_cost_display(summary.total_cost_usd, unpriced)
}

fn session_count_label(count: usize) -> String {
    if count == 1 {
        "1 session".to_string()
    } else {
        format!("{count} sessions")
    }
}

/// Footer keys for the screen opened with `S`: browse and expand only.
pub fn browse_footer(theme: &Theme) -> Vec<Span<'static>> {
    vec![
        Span::styled("[Esc]", Style::default().fg(theme.keybind_key)),
        Span::raw(" back  "),
        Span::styled("[Enter]", Style::default().fg(theme.keybind_key)),
        Span::raw(" expand  "),
        Span::styled("[j/k]", Style::default().fg(theme.keybind_key)),
        Span::raw(" navigate"),
    ]
}

/// Merge-conflict suggestions with the `[f]` selection marker.
fn suggestion_lines(summary: &CompletionSummaryData, theme: &Theme) -> Vec<Line<'static>> {
    if summary.suggestions.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        Line::raw(""),
        Line::from(vec![
            Span::raw("  "),
            Span::styled(
                "Merge Conflicts:",
                Style::default()
                    .fg(theme.accent_warning)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    for (i, suggestion) in summary.suggestions.iter().enumerate() {
        let is_selected = i == summary.selected_suggestion;
        let prefix = if is_selected {
            format!(" {} ", icons::get(IconId::Selector))
        } else {
            "   ".to_string()
        };
        let style = if is_selected {
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.accent_warning)
        };
        let safe_message = crate::tui::screens::sanitize_for_terminal(&suggestion.message);
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(
                format!("{}PR #{} — {}", prefix, suggestion.pr_number, safe_message),
                style,
            ),
        ]));
        if !suggestion.conflicting_files.is_empty() {
            let files_str = suggestion
                .conflicting_files
                .iter()
                .take(3)
                .map(|f| crate::tui::screens::sanitize_for_terminal(f))
                .collect::<Vec<_>>()
                .join(", ");
            let suffix = if suggestion.conflicting_files.len() > 3 {
                format!(" (+{})", suggestion.conflicting_files.len() - 3)
            } else {
                String::new()
            };
            lines.push(Line::from(vec![
                Span::raw("      Files: "),
                Span::styled(
                    format!("{}{}", files_str, suffix),
                    Style::default().fg(theme.text_muted),
                ),
            ]));
        }
    }
    lines
}

#[cfg(test)]
#[path = "session_summary_tests.rs"]
mod tests;
