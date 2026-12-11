use super::*;
use std::time::Instant;

fn make_app() -> crate::tui::app::App {
    crate::tui::make_test_app("maestro-tui-app-test")
}

fn make_app_with_flags(flags: crate::flags::store::FeatureFlags) -> crate::tui::app::App {
    let mut app = crate::tui::make_test_app("maestro-tui-app-test");
    app.flags = flags;
    app
}

#[tokio::test]
async fn poll_ci_status_skips_fix_when_ci_auto_fix_flag_disabled() {
    use crate::provider::github::ci::PendingPrCheck;
    let flags = crate::flags::store::FeatureFlags::new(
        std::collections::HashMap::new(),
        vec![],
        vec!["ci_auto_fix".to_string()],
    );
    let mut app = make_app_with_flags(flags);
    app.ci_poller.add_check(PendingPrCheck {
        pr_number: 99,
        issue_number: 42,
        branch: "feat/test".to_string(),
        fix_attempt: 0,
        check_count: 0,
        awaiting_fix_ci: false,
        created_at: Instant::now()
            .checked_sub(Duration::from_secs(120))
            .unwrap_or_else(Instant::now),
    });
    app.ci_poller.last_ci_poll = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    // poll_ci_status with Flag::CiAutoFix disabled — no fix sessions spawned.
    // The checker will fail (no gh in tests), but auto_fix_enabled is false so
    // CiPollAction::Abandon is chosen — no fix session enqueued.
    app.poll_ci_status().await;
    assert!(
        app.pending_session_launches.is_empty(),
        "poll_ci_status must not spawn fix session when Flag::CiAutoFix is disabled"
    );
}

#[tokio::test]
async fn poll_ci_status_uses_provider_ci_status_once_per_tick() {
    use crate::provider::github::ci::PendingPrCheck;
    use crate::provider::github::client::mock::MockGitHubClient;
    use crate::provider::types::CiStatus;

    let mock = MockGitHubClient::new();
    mock.set_ci_status_for_pr(123, CiStatus::Pending);

    let mut app = make_app();
    app.github_client = Some(std::sync::Arc::new(mock.clone()));
    app.ci_poller.add_check(PendingPrCheck {
        pr_number: 123,
        issue_number: 42,
        branch: "feat/test".to_string(),
        fix_attempt: 0,
        check_count: 0,
        awaiting_fix_ci: false,
        created_at: Instant::now()
            .checked_sub(Duration::from_secs(120))
            .unwrap_or_else(Instant::now),
    });
    app.ci_poller.last_ci_poll = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);

    app.poll_ci_status().await;

    assert_eq!(mock.ci_status_for_pr_calls(), vec![123]);
}

// --- Issue #695: auto-path back-compat (gate clause must be absent) ---

#[tokio::test]
async fn ci_auto_fix_path_prompt_has_no_gate_clause() {
    use crate::provider::github::ci::PendingPrCheck;
    use crate::provider::github::client::mock::MockGitHubClient;
    use crate::provider::types::CiStatus;

    let flags = crate::flags::store::FeatureFlags::new(
        std::collections::HashMap::from([("ci_auto_fix".to_string(), true)]),
        vec!["ci_auto_fix".to_string()],
        vec![],
    );
    let mut app = make_app_with_flags(flags);

    let mock = MockGitHubClient::new();
    mock.set_ci_status_for_pr(
        5,
        CiStatus::Failed {
            summary: "build broken".into(),
        },
    );
    mock.set_ci_logs_for_check("feat/auto", "compile error: missing semicolon");
    app.github_client = Some(std::sync::Arc::new(mock));

    app.ci_poller.add_check(PendingPrCheck {
        pr_number: 5,
        issue_number: 5,
        branch: "feat/auto".to_string(),
        fix_attempt: 0,
        check_count: 0,
        awaiting_fix_ci: false,
        created_at: Instant::now()
            .checked_sub(Duration::from_secs(120))
            .unwrap_or_else(Instant::now),
    });
    app.ci_poller.last_ci_poll = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);

    app.poll_ci_status().await;

    assert_eq!(
        app.pending_session_launches.len(),
        1,
        "auto path with CiAutoFix=true must spawn one fix session"
    );
    let prompt = &app.pending_session_launches[0].prompt;
    assert!(
        !prompt.contains("Before pushing"),
        "auto path must NOT inject the manual gate clause; got: {}",
        prompt
    );
}

// --- Issue #125: CI check details field ---

#[test]
fn app_ci_check_details_field_defaults_to_empty() {
    let app = make_app();
    assert!(app.ci_poller.ci_check_details.is_empty());
}

#[test]
fn ci_check_details_can_be_populated_and_read() {
    let mut app = make_app();
    let detail = crate::provider::types::CheckRun {
        name: "build".into(),
        status: crate::provider::types::CheckStatus::Completed,
        conclusion: crate::provider::types::CheckConclusion::Success,
        started_at: None,
        elapsed_secs: Some(42),
    };
    app.ci_poller.ci_check_details.insert(99, vec![detail]);
    assert_eq!(app.ci_poller.ci_check_details.len(), 1);
    assert_eq!(app.ci_poller.ci_check_details[&99][0].name, "build");
}

#[test]
fn ci_check_details_keyed_by_pr_number() {
    let mut app = make_app();
    let detail = crate::provider::types::CheckRun {
        name: "test".into(),
        status: crate::provider::types::CheckStatus::InProgress,
        conclusion: crate::provider::types::CheckConclusion::None,
        started_at: None,
        elapsed_secs: None,
    };
    app.ci_poller.ci_check_details.insert(55, vec![detail]);
    assert!(app.ci_poller.ci_check_details.contains_key(&55));
    assert!(!app.ci_poller.ci_check_details.contains_key(&10));
}

/// #1757: CI passing marks the session of the PR, so the Dashboard stepper
/// keeps `✓ CI` after the poller drops the PR's checks. Both the first
/// pass and the pass after a fix count.
#[tokio::test]
async fn poll_ci_status_marks_the_session_ci_passed() {
    use crate::provider::github::ci::PendingPrCheck;
    use crate::provider::github::client::mock::MockGitHubClient;
    use crate::provider::types::CiStatus;
    use crate::session::types::Session;

    for awaiting_fix_ci in [false, true] {
        let mock = MockGitHubClient::new();
        mock.set_ci_status_for_pr(7, CiStatus::Passed);
        let mut app = make_app();
        app.github_client = Some(std::sync::Arc::new(mock));
        let mut s = Session::new("task".into(), "m".into(), "o".into(), Some(42), None);
        s.pr_number = Some(7);
        let id = s.id;
        app.pool.enqueue(s);
        let _ = app.pool.try_promote();
        app.ci_poller.add_check(PendingPrCheck {
            pr_number: 7,
            issue_number: 42,
            branch: "feat/x".to_string(),
            fix_attempt: 0,
            check_count: 0,
            awaiting_fix_ci,
            created_at: Instant::now(),
        });
        app.ci_poller.last_ci_poll = Instant::now()
            .checked_sub(Duration::from_secs(120))
            .unwrap_or_else(Instant::now);

        app.poll_ci_status().await;

        let s = app.pool.get_session(id).expect("session");
        assert!(s.ci_passed, "awaiting_fix_ci = {awaiting_fix_ci}");
        assert!(app.ci_poller.pending_pr_checks.is_empty());
    }
}
