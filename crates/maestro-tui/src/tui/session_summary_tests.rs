use crate::session::types::SessionStatus;
use crate::tui::app::types::{CompletionSessionLine, CompletionSummaryData, TuiMode};
use ratatui::{Terminal, backend::TestBackend};

fn completed_line(
    issue: u64,
    cost_usd: f64,
    elapsed: &str,
    pr_link: &str,
) -> CompletionSessionLine {
    CompletionSessionLine {
        session_id: uuid::Uuid::from_u128(issue as u128),
        label: format!("#{issue}"),
        status: SessionStatus::Completed,
        cost_usd,
        cost_unknown: false,
        elapsed: elapsed.to_string(),
        pr_link: pr_link.to_string(),
        error_summary: String::new(),
        gate_failures: vec![],
        worktree_path: None,
        issue_number: Some(issue),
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

/// A realistic success run: two completed sessions, one with its PR link.
fn successful_run() -> CompletionSummaryData {
    let sessions = vec![
        completed_line(
            1496,
            0.42,
            "3m",
            "https://github.com/CarlosDanielDev/maestro/pull/1602",
        ),
        completed_line(1497, 0.27, "5m", ""),
    ];
    CompletionSummaryData {
        session_count: sessions.len(),
        total_cost_usd: sessions.iter().map(|s| s.cost_usd).sum(),
        sessions,
        suggestions: vec![],
        selected_suggestion: 0,
    }
}

#[test]
fn run_summary_replaces_completion_overlay() {
    let screen = render_completion(successful_run());

    assert_no_marker_before(&screen, "#1496");

    assert!(
        screen.contains("Run summary"),
        "completion path must draw the Run summary screen:\n{screen}"
    );
    assert!(
        !screen.contains("Session Complete"),
        "the old completion overlay title must be gone:\n{screen}"
    );
    assert!(
        screen.contains("pull/1602"),
        "the PR that [o] opens must be visible on the completion path:\n{screen}"
    );
}

/// The row's text before its status word must hold no selection marker
/// (`>`) and no expand or collapse icon. The status glyph itself is fine.
fn assert_no_marker_before(screen: &str, label: &str) {
    use crate::tui::icons::{self, IconId};
    let row = screen
        .lines()
        .find(|l| l.contains(label))
        .unwrap_or_else(|| panic!("no row for {label}:\n{screen}"));
    let prefix = row.split("COMPLETED").next().unwrap_or("");
    let expand = icons::get(IconId::Expand);
    let collapse = icons::get(IconId::Collapse);
    assert!(
        !prefix.contains('>') && !prefix.contains(expand) && !prefix.contains(collapse),
        "no selection marker or expand icon on the completion path, found {prefix:?} in {row:?}"
    );
}

#[test]
fn run_summary_shows_every_pr_link_at_80x24() {
    let sessions: Vec<_> = (1..=4)
        .map(|n| {
            completed_line(
                1600 + n,
                0.10,
                "2m",
                &format!(
                    "https://github.com/CarlosDanielDev/maestro/pull/{}",
                    1700 + n
                ),
            )
        })
        .collect();
    let summary = CompletionSummaryData {
        session_count: sessions.len(),
        total_cost_usd: sessions.iter().map(|s| s.cost_usd).sum(),
        sessions,
        suggestions: vec![],
        selected_suggestion: 0,
    };
    let screen = render_completion(summary);

    for n in 1701..=1704 {
        assert!(
            screen.contains(&format!("pull/{n}")),
            "PR {n} must be visible at 80x24:\n{screen}"
        );
    }
}

#[test]
fn run_summary_title_uses_singular_for_one_session() {
    let mut summary = successful_run();
    summary.sessions.truncate(1);
    summary.session_count = 1;
    let screen = render_completion(summary);

    assert!(
        screen.contains("Run summary (1 session)"),
        "one session must read 'session', not 'sessions':\n{screen}"
    );
}

#[test]
fn run_summary_snapshot_80x24() {
    let screen = render_completion(successful_run());
    insta::assert_snapshot!("run_summary_snapshot_80x24", screen);
}

#[test]
fn run_summary_unpriced_session_shows_unknown_cost() {
    // #1755: an unpriced model reads `$?` in the row and the total.
    let mut unpriced = completed_line(1755, 0.0, "1m", "");
    unpriced.cost_unknown = true;
    let summary = CompletionSummaryData {
        session_count: 1,
        total_cost_usd: 0.0,
        sessions: vec![unpriced],
        suggestions: vec![],
        selected_suggestion: 0,
    };
    let screen = render_completion(summary);

    assert!(screen.contains("Total Cost: $?"), "{screen}");
    assert!(screen.contains("#1755  $?"), "{screen}");
    // The status bar's own `$0.00 spent` is the app total, not this overlay.
    assert!(!screen.contains("Total Cost: $0.00"), "{screen}");
    assert!(!screen.contains("#1755  $0.00"), "{screen}");
}

#[test]
fn run_summary_sub_cent_costs_use_ds_money() {
    // #1755: `<$0.01` under a cent, like every other TUI dollar.
    let line = completed_line(1755, 0.004, "1m", "");
    let summary = CompletionSummaryData {
        session_count: 1,
        total_cost_usd: 0.004,
        sessions: vec![line],
        suggestions: vec![],
        selected_suggestion: 0,
    };
    let screen = render_completion(summary);
    assert!(screen.contains("Total Cost: <$0.01"), "{screen}");
    assert!(screen.contains("#1755  <$0.01"), "{screen}");
}
