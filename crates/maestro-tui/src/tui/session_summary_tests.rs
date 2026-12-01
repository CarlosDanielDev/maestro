use crate::session::types::SessionStatus;
use crate::tui::app::types::{CompletionSessionLine, CompletionSummaryData, TuiMode};
use ratatui::{Terminal, backend::TestBackend};

fn completed_line() -> CompletionSessionLine {
    CompletionSessionLine {
        session_id: uuid::Uuid::nil(),
        label: "#1496".to_string(),
        status: SessionStatus::Completed,
        cost_usd: 0.42,
        elapsed: "3m".to_string(),
        pr_link: String::new(),
        error_summary: String::new(),
        gate_failures: vec![],
        worktree_path: None,
        issue_number: Some(1496),
        model: "opus".to_string(),
        agent_id: None,
    }
}

/// Renders the whole app frame at 80x24 and returns the screen text.
fn render_completion(summary: CompletionSummaryData) -> String {
    let mut app = crate::tui::make_test_app("maestro-run-summary-test");
    app.tui_mode = TuiMode::CompletionSummary;
    app.completion_summary = Some(summary);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("terminal");
    terminal
        .draw(|f| crate::tui::ui::draw(f, &mut app))
        .expect("draw");
    format!("{}", terminal.backend())
}

fn one_completed_session() -> CompletionSummaryData {
    CompletionSummaryData {
        session_count: 1,
        total_cost_usd: 0.42,
        sessions: vec![completed_line()],
        suggestions: vec![],
        selected_suggestion: 0,
    }
}

#[test]
fn run_summary_replaces_completion_overlay() {
    let screen = render_completion(one_completed_session());

    assert!(
        screen.contains("Run summary"),
        "completion path must draw the Run summary screen:\n{screen}"
    );
    assert!(
        !screen.contains("Session Complete"),
        "the old completion overlay title must be gone:\n{screen}"
    );
}

#[test]
fn run_summary_snapshot_80x24() {
    let screen = render_completion(one_completed_session());
    insta::assert_snapshot!("run_summary_snapshot_80x24", screen);
}
