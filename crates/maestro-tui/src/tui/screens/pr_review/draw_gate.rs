//! Lines and bars for the PR screen that say what a PR needs before a write:
//! the session that wrote it, the check counts, the merge gate, and the armed
//! bar for an open merge or re-run dialog.

use super::PrReviewScreen;
use super::modal::{PrModal, merge_block_reason};
use super::session::{SessionLink, session_for_pr};
use crate::provider::merge_gate::{check_failed, check_running};
use crate::provider::types::PullRequest;
use crate::tui::screens::sanitize_for_terminal;
use crate::tui::theme::Theme;
use crate::tui::widgets::armed_bar::{ARMED_BAR_HEIGHT, ArmedBar};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
};
use std::time::Instant;

const LABEL_WIDTH: usize = 11;

/// `  Session:` · model · cost · worktree, or who opened the PR by hand.
pub(super) fn session_line(
    pr: &PullRequest,
    sessions: &[SessionLink],
    theme: &Theme,
) -> Line<'static> {
    let text = match session_for_pr(pr, sessions) {
        Some(link) => format!(
            "{} · ${:.2} · {}",
            sanitize_for_terminal(&link.model),
            link.cost_usd,
            link.worktree
                .as_ref()
                .map(|p| sanitize_for_terminal(&p.display().to_string()))
                .unwrap_or_else(|| "no worktree".to_string()),
        ),
        None => format!("not from maestro · @{}", sanitize_for_terminal(&pr.author)),
    };
    labelled("Session", text, theme.text_primary, theme)
}

/// `  Checks:` counts, with the names of the failed checks.
pub(super) fn checks_line(pr: &PullRequest, theme: &Theme) -> Line<'static> {
    if pr.checks.is_empty() {
        return labelled(
            "Checks",
            "none reported".into(),
            theme.text_secondary,
            theme,
        );
    }
    let failed: Vec<&str> = pr
        .checks
        .iter()
        .filter(|c| check_failed(c))
        .map(|c| c.name.as_str())
        .collect();
    let running = pr.checks.iter().filter(|c| check_running(c)).count();
    let passed = pr.checks.len() - failed.len() - running;
    let mut text = format!("{} passed", passed);
    if running > 0 {
        text = format!("{running} running · {text}");
    }
    let (text, color) = if failed.is_empty() {
        (text, theme.text_primary)
    } else {
        let names: Vec<String> = failed.iter().map(|n| sanitize_for_terminal(n)).collect();
        (
            format!("{} failed ({}) · {}", failed.len(), names.join(", "), text),
            theme.accent_error,
        )
    };
    labelled("Checks", text, color, theme)
}

/// `  Merge:` the gate in words: blocked with the reasons, or ready.
pub(super) fn gate_line(
    pr: &PullRequest,
    sessions: &[SessionLink],
    theme: &Theme,
) -> Line<'static> {
    match merge_block_reason(pr, sessions) {
        Some(reason) => labelled("Merge", reason, theme.accent_error, theme),
        None => labelled(
            "Merge",
            "ready · M, then Enter twice".into(),
            theme.accent_success,
            theme,
        ),
    }
}

/// Session label for a list row: `maestro #42`, or `no session` for a PR opened by hand.
pub(super) fn list_session_label(pr: &PullRequest, sessions: &[SessionLink]) -> String {
    match session_for_pr(pr, sessions) {
        Some(link) => format!("maestro #{}", link.issue_number),
        None => "no session".to_string(),
    }
}

/// The CI word of a list row, then a conflict or requested changes, so a
/// PR's state shows whichever group it sits in (#1692).
pub(super) fn list_state_label(pr: &PullRequest) -> String {
    let mut label = ci_word(pr).to_string();
    if pr.merge_state_status == "DIRTY" {
        label.push_str("  conflict");
    }
    if pr.review_decision == "CHANGES_REQUESTED" {
        label.push_str("  changes requested");
    }
    label
}

/// One word for the CI column of a list row.
fn ci_word(pr: &PullRequest) -> &'static str {
    if pr.checks.is_empty() {
        "no CI"
    } else if pr.checks.iter().any(check_failed) {
        "CI failed"
    } else if pr.checks.iter().any(check_running) {
        "CI running"
    } else {
        "CI passed"
    }
}

/// One status line at the bottom of the screen, under the border.
pub(super) fn draw_status(screen: &PrReviewScreen, f: &mut Frame, area: Rect, theme: &Theme) {
    let Some(status) = screen.status.as_ref() else {
        return;
    };
    if area.height < 3 {
        return;
    }
    let row = Rect::new(
        area.x + 1,
        area.y + area.height - 2,
        area.width.saturating_sub(2),
        1,
    );
    let line = Line::from(Span::styled(
        sanitize_for_terminal(status),
        Style::default().fg(theme.accent_info),
    ));
    f.render_widget(ratatui::widgets::Paragraph::new(line), row);
}

/// Armed bar at the bottom of `area` for an open dialog. Nothing when no dialog is open.
pub(super) fn draw_modal(screen: &PrReviewScreen, f: &mut Frame, area: Rect, theme: &Theme) {
    let Some(modal) = screen.modal.as_ref() else {
        return;
    };
    if area.height < ARMED_BAR_HEIGHT {
        return;
    }
    let bar = Rect::new(
        area.x,
        area.y + area.height - ARMED_BAR_HEIGHT,
        area.width,
        ARMED_BAR_HEIGHT,
    );
    let now = Instant::now();
    match modal {
        PrModal::Merge(dialog) => {
            let sha = if dialog.head_sha.is_empty() {
                "unknown".to_string()
            } else {
                sanitize_for_terminal(&dialog.head_sha.chars().take(7).collect::<String>())
            };
            let description = format!(
                "gh pr merge {} --squash --match-head-commit {}",
                dialog.pr_number, sha
            );
            ArmedBar::new(&dialog.armed, &description, now)
                .to(&dialog.base)
                .render(f, bar, theme);
        }
        PrModal::Rerun { run_id, armed, .. } => {
            let description = format!("gh run rerun {run_id} --failed");
            ArmedBar::new(armed, &description, now).render(f, bar, theme);
        }
    }
}

fn labelled(
    label: &str,
    text: String,
    color: ratatui::style::Color,
    theme: &Theme,
) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {:<width$}", format!("{label}:"), width = LABEL_WIDTH),
            Style::default().fg(theme.text_secondary),
        ),
        Span::styled(text, Style::default().fg(color)),
    ])
}
