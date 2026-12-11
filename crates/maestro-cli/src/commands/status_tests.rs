use super::*;
use crate::session::types::{Session, SessionStatus};
use crate::state::types::MaestroState;

fn make_cost_session(agent_id: Option<&str>, issue_number: Option<u64>, cost: f64) -> Session {
    let mut s = Session::new(
        "test".into(),
        "model".into(),
        "orchestrator".into(),
        issue_number,
        None,
    );
    s.agent_id = agent_id.map(str::to_string);
    s.cost_usd = cost;
    s.status = SessionStatus::Completed;
    s
}

#[test]
fn format_cost_report_empty_state_returns_header_only() {
    let state = MaestroState::default();
    let report = format_cost_report(&state);
    assert!(report.contains("=== Maestro Spending Report ==="));
    assert!(report.contains("Total: $0.00"));
    assert!(
        !report.contains("Per-provider breakdown"),
        "empty state must not include rollup section"
    );
}

#[test]
fn format_cost_report_three_sessions_two_providers() {
    let mut state = MaestroState {
        sessions: vec![
            make_cost_session(Some("claude"), Some(301), 0.15),
            make_cost_session(Some("claude"), Some(302), 0.08),
            make_cost_session(Some("minimax"), Some(303), 0.00),
        ],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_cost_report(&state);

    assert!(report.contains("=== Per-provider breakdown ==="));
    assert!(report.contains("claude"));
    assert!(report.contains("minimax"));

    let claude_pos = report.find("claude").expect("claude row present");
    let minimax_pos = report.find("minimax").expect("minimax row present");
    assert!(
        claude_pos < minimax_pos,
        "BTreeMap ordering: claude before minimax"
    );
}

#[test]
fn format_cost_report_ollama_zero_cost_shows_free_marker() {
    let mut state = MaestroState {
        sessions: vec![make_cost_session(Some("ollama"), Some(400), 0.0)],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_cost_report(&state);
    assert!(report.contains("ollama"));
    assert!(
        report.contains("(free)"),
        "zero-cost provider must carry (free) marker; got:\n{}",
        report
    );
}

#[test]
fn format_cost_report_minimax_zero_cost_shows_free_marker() {
    let mut state = MaestroState {
        sessions: vec![make_cost_session(Some("minimax"), Some(500), 0.0)],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_cost_report(&state);
    assert!(report.contains("minimax"));
    assert!(report.contains("(free)"));
}

#[test]
fn format_cost_report_session_with_no_agent_id_groups_under_unknown() {
    let mut state = MaestroState {
        sessions: vec![make_cost_session(None, Some(42), 0.05)],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_cost_report(&state);
    assert!(report.contains("unknown"));
    assert!(
        !report.contains("(free)"),
        "non-zero cost must NOT show (free) marker; got:\n{}",
        report
    );
}

// --- Issue #1155: unknown cost is not $0.00 and not (free) ---

#[test]
fn format_cost_report_unpriced_session_shows_unknown_not_free() {
    let mut s = make_cost_session(Some("claude"), Some(1155), 0.0);
    s.cost_unknown = true;
    let mut state = MaestroState {
        sessions: vec![s],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_cost_report(&state);
    assert!(
        !report.contains("(free)"),
        "unpriced provider must not be marked free; got:\n{report}"
    );
    assert!(report.contains("(cost unknown)"), "got:\n{report}");
    assert!(report.contains("#1155   $?"), "got:\n{report}");
}

#[test]
fn format_status_report_unpriced_session_shows_unknown_cost() {
    let mut s = make_cost_session(Some("claude"), Some(1155), 0.0);
    s.cost_unknown = true;
    let state = MaestroState {
        sessions: vec![s],
        ..Default::default()
    };
    let report = format_status_report(&state);
    assert!(report.contains("#1155 COMPLETED $?"), "got:\n{report}");
    assert!(!report.contains("COMPLETED $0.00"), "got:\n{report}");
}

// --- Issue #1755: totals hide unpriced sessions behind `$0.00` ---

fn unpriced_state(extra: Vec<Session>) -> MaestroState {
    let mut s = make_cost_session(Some("claude"), None, 0.0);
    s.model = "glm-4.5-air".into();
    s.cost_unknown = true;
    let mut sessions = vec![s];
    sessions.extend(extra);
    let mut state = MaestroState {
        sessions,
        ..Default::default()
    };
    state.update_total_cost();
    state
}

#[test]
fn cost_report_unpriced_model_not_free() {
    let report = format_cost_report(&unpriced_state(vec![]));
    assert!(report.contains("Total: $?\n"), "got:\n{report}");
    assert!(report.contains("claude     $? (1 session (cost unknown))"));
    assert!(
        report.contains("1 session ran on a model maestro has no price for"),
        "unpriced note missing; got:\n{report}"
    );
    assert!(!report.contains("$0.00"), "got:\n{report}");
    assert!(!report.contains("(free)"), "got:\n{report}");
}

#[test]
fn cost_report_mixed_priced_and_unpriced_adds_unknown_to_total() {
    let priced = make_cost_session(Some("claude"), Some(7), 0.15);
    let report = format_cost_report(&unpriced_state(vec![priced]));
    assert!(report.contains("Total: $0.15 + $?\n"), "got:\n{report}");
    assert!(report.contains("claude     $0.15 + $? (2 sessions (cost unknown))"));
}

#[test]
fn status_unpriced_model_unknown() {
    let report = format_status_report(&unpriced_state(vec![]));
    assert!(report.contains("Total cost: $?\n"), "got:\n{report}");
    assert!(report.contains("COMPLETED $?"), "got:\n{report}");
    assert!(
        report.contains("1 session ran on a model maestro has no price for"),
        "unpriced note missing; got:\n{report}"
    );
    assert!(!report.contains("$0.00"), "got:\n{report}");
}

#[test]
fn status_all_priced_sessions_print_no_unpriced_note() {
    let mut state = MaestroState {
        sessions: vec![make_cost_session(Some("claude"), Some(8), 0.0)],
        ..Default::default()
    };
    state.update_total_cost();
    let report = format_status_report(&state);
    assert!(report.contains("Total cost: $0.00\n"), "got:\n{report}");
    assert!(!report.contains("no price"), "got:\n{report}");
}

// --- Issue #1149: STALE display ---

fn make_status_session(status: SessionStatus, owner_pid: Option<u32>) -> Session {
    let mut s = Session::new(
        "stale-check".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(42),
        None,
    );
    s.status = status;
    s.owner_pid = owner_pid;
    s.started_at = Some(chrono::Utc::now() - chrono::Duration::seconds(60));
    s
}

#[test]
fn status_report_marks_dead_owner_running_session_as_stale() {
    let dead = crate::system::process::testing::dead_process_pid();
    let mut state = MaestroState {
        sessions: vec![make_status_session(SessionStatus::Running, Some(dead))],
        ..Default::default()
    };
    state.update_total_cost();

    let report = format_status_report(&state);

    assert!(
        report.contains("STALE"),
        "dead-owner session must show STALE; got:\n{report}"
    );
    assert!(
        !report.contains("RUNNING"),
        "dead-owner session must not show RUNNING; got:\n{report}"
    );
    assert!(
        report.contains("0 active"),
        "stale session must not count as active; got:\n{report}"
    );
    assert!(
        report.contains("clean --stale"),
        "report must tell the user how to clean up; got:\n{report}"
    );
}

#[test]
fn status_report_live_owner_session_still_runs() {
    let mut state = MaestroState {
        sessions: vec![make_status_session(
            SessionStatus::Running,
            Some(std::process::id()),
        )],
        ..Default::default()
    };
    state.update_total_cost();

    let report = format_status_report(&state);

    assert!(report.contains("RUNNING"));
    assert!(!report.contains("STALE"));
    assert!(report.contains("1 active"));
    assert!(
        !report.contains("clean --stale"),
        "no cleanup hint without stale sessions; got:\n{report}"
    );
}

#[test]
fn status_report_legacy_session_without_owner_shows_running() {
    let mut state = MaestroState {
        sessions: vec![make_status_session(SessionStatus::Running, None)],
        ..Default::default()
    };
    state.update_total_cost();

    let report = format_status_report(&state);

    assert!(
        report.contains("RUNNING"),
        "pre-#1149 session without owner_pid keeps its label"
    );
    assert!(report.contains("1 active"));
    assert!(!report.contains("STALE"));
}

#[test]
fn status_report_terminal_session_with_dead_owner_stays_completed() {
    let dead = crate::system::process::testing::dead_process_pid();
    let mut state = MaestroState {
        sessions: vec![make_status_session(SessionStatus::Completed, Some(dead))],
        ..Default::default()
    };
    state.update_total_cost();

    let report = format_status_report(&state);

    assert!(report.contains("COMPLETED"));
    assert!(!report.contains("STALE"));
    assert!(!report.contains("clean --stale"));
}
