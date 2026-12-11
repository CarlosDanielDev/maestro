//! Snapshot tests for the Run summary at 80×24, on the completion path.
//!
//! Two variants:
//!   1. Success: "Run summary" title, success-keys footer.
//!   2. Failed gates: failed session expanded, recovery-keys footer
//!      (s/g/r/v/q), worktree-path line.
//!
//! Issue #1496: the completion overlay is gone; these drive the merged screen.
use super::*;
use crate::session::types::SessionStatus;
use crate::tui::app::types::{CompletionSessionLine, CompletionSummaryData, GateFailureInfo};
use crate::tui::theme::Theme;
use insta::assert_snapshot;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn term_80x24() -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(80, 24)).unwrap()
}

/// Draws the completion path the way `ui::draw` does.
fn draw_run(f: &mut ratatui::Frame, summary: &CompletionSummaryData, theme: &Theme) {
    let state = crate::tui::ui::completion_run_state(summary);
    let footer = crate::tui::ui::completion_footer_spans(summary, theme);
    crate::tui::session_summary::draw_session_summary(
        f,
        summary,
        Some(&state),
        f.area(),
        theme,
        footer,
        false,
    );
}

fn line_for(session: &Session) -> CompletionSessionLine {
    CompletionSessionLine {
        session_id: session.id,
        label: format!("#{}", session.issue_number.unwrap_or(0)),
        status: session.status,
        cost_usd: session.cost_usd,
        cost_unknown: false,
        elapsed: session.elapsed_display(),
        pr_link: String::new(),
        error_summary: String::new(),
        gate_failures: session
            .gate_results
            .iter()
            .filter(|r| !r.passed)
            .map(|r| GateFailureInfo {
                gate: r.gate.clone(),
                message: r.message.clone(),
            })
            .collect(),
        worktree_path: session.worktree_path.clone(),
        issue_number: session.issue_number,
        model: session.model.clone(),
        agent_id: session.agent_id.clone(),
    }
}

#[test]
fn snapshot_run_summary_success_80x24() {
    let mut term = term_80x24();
    let theme = Theme::dark();
    let session = make_session(SessionStatus::Completed, Some(42));
    let summary = CompletionSummaryData {
        sessions: vec![line_for(&session)],
        total_cost_usd: session.cost_usd,
        session_count: 1,
        suggestions: vec![],
        selected_suggestion: 0,
    };

    term.draw(|f| {
        draw_run(f, &summary, &theme);
    })
    .unwrap();

    assert_snapshot!(term.backend());
}

#[test]
fn snapshot_run_summary_failed_gates_80x24() {
    let mut term = term_80x24();
    let theme = Theme::dark();
    let session = make_failed_gates_session();
    let summary = CompletionSummaryData {
        sessions: vec![line_for(&session)],
        total_cost_usd: session.cost_usd,
        session_count: 1,
        suggestions: vec![],
        selected_suggestion: 0,
    };

    term.draw(|f| {
        draw_run(f, &summary, &theme);
    })
    .unwrap();

    assert_snapshot!(term.backend());
}
