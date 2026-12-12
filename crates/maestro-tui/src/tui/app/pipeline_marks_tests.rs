//! #1757 (judge #1828): the push mark lands on the session that pushed,
//! the CI mark on every session of the PR, and a new push clears CI.

use crate::git::MockGitOps;
use crate::provider::github::ci::PendingPrCheck;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::types::CiStatus;
use crate::session::types::{CiFixContext, Session, SessionStatus};
use crate::state::types::PendingIssueCompletion;
use crate::tui::app::App;
use crate::tui::app::auto_pr_phase::PrPhaseOutcome;
use crate::tui::app::completion_git::CompletionGitOutcome;
use crate::tui::app::completion_job::CompletionJobOutcome;
use crate::tui::app::completion_pipeline::completion_off_loop_tests::{
    config_auto_pr_disabled, enqueue_pending_completion, make_app_with,
};
use crate::tui::screens::dashboard::rows::pipeline_stage;
use std::time::{Duration, Instant};

fn fix_context(pr_number: u64, issue_number: u64) -> CiFixContext {
    CiFixContext {
        pr_number,
        issue_number,
        branch: "feat/x".into(),
        attempt: 1,
    }
}

/// The session that opened PR #7 and the CI fix session working on it
/// share issue #42; CI passing marks both.
#[tokio::test]
async fn ci_pass_marks_every_session_of_the_pr() {
    let mock = MockGitHubClient::new();
    mock.set_ci_status_for_pr(7, CiStatus::Passed);
    let mut app = crate::tui::make_test_app("pipeline-marks-ci");
    app.github_client = Some(std::sync::Arc::new(mock));
    let mut opened = Session::new("a".into(), "m".into(), "o".into(), Some(42), None);
    opened.pr_number = Some(7);
    let mut fix = Session::new("b".into(), "m".into(), "o".into(), Some(42), None);
    fix.ci_fix_context = Some(fix_context(7, 42));
    let other = Session::new("c".into(), "m".into(), "o".into(), Some(43), None);
    let ids = [opened.id, fix.id, other.id];
    for s in [opened, fix, other] {
        app.pool.enqueue(s);
    }
    let _ = app.pool.try_promote();
    app.ci_poller.add_check(PendingPrCheck {
        pr_number: 7,
        issue_number: 42,
        branch: "feat/x".into(),
        created_at: Instant::now(),
        check_count: 0,
        fix_attempt: 1,
        awaiting_fix_ci: false,
    });
    app.ci_poller.last_ci_poll = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);

    app.poll_ci_status().await;

    let passed = |i: usize| app.pool.get_session(ids[i]).expect("session").ci_passed;
    assert!(passed(0), "the session that opened the PR");
    assert!(passed(1), "the CI fix session");
    assert!(!passed(2), "a session on another PR");
}

/// A new push to PR #100 (here a CI fix) means its CI has not run on the
/// new head yet: `ci_passed` goes back to false.
#[tokio::test]
async fn a_new_push_clears_ci_passed() {
    let mut app = make_app_with(config_auto_pr_disabled(), MockGitOps::new());
    enqueue_pending_completion(&mut app, 1757, "maestro/issue-1757", "/tmp".into());
    let mut completion = app.pending_issue_completions.remove(0);
    completion.is_ci_fix = true;
    {
        let s = &mut app.pool.find_by_issue_mut(1757).expect("session").session;
        completion.session_id = Some(s.id);
        s.ci_fix_context = Some(fix_context(100, 1757));
        s.ci_passed = true;
    }
    let outcome = CompletionJobOutcome {
        completion,
        all_required_passed: None,
        gate_results: vec![],
        deferred_logs: vec![],
        push_outcome: Some(CompletionGitOutcome {
            committed_clean: true,
            error_message: None,
        }),
        labels: None,
        pr: None,
        gh_auth_recovered: false,
    };

    app.apply_completion_outcome(outcome).await;

    let s = &app.pool.find_by_issue_mut(1757).expect("session").session;
    assert!(!s.ci_passed);
}

fn push(committed_clean: bool) -> CompletionGitOutcome {
    CompletionGitOutcome {
        committed_clean,
        error_message: (!committed_clean).then(|| "rejected".to_string()),
    }
}

/// An app whose issue #1757 has two sessions: the one that just finished
/// (its id is on the completion) and an older one for the same issue.
fn two_sessions() -> (App, PendingIssueCompletion, uuid::Uuid) {
    let mut app = make_app_with(config_auto_pr_disabled(), MockGitOps::new());
    let older = Session::new("old".into(), "m".into(), "o".into(), Some(1757), None);
    let older_id = older.id;
    app.pool.enqueue(older);
    let _ = app.pool.try_promote();
    // #1848: it ended, so its worktree is free for the next session.
    app.pool.finalize_and_teardown(older_id);
    enqueue_pending_completion(&mut app, 1757, "maestro/issue-1757", "/tmp".into());
    let mut completion = app.pending_issue_completions.remove(0);
    let pusher = (app.pool.all_sessions().into_iter())
        .find(|s| s.id != older_id)
        .map(|s| s.id);
    completion.session_id = pusher;
    if let Some(s) = pusher.and_then(|id| app.pool.get_session_mut(id)) {
        s.status = SessionStatus::Completed;
    }
    (app, completion, older_id)
}

fn apply(
    completion: PendingIssueCompletion,
    pushed: bool,
    pr: Option<PrPhaseOutcome>,
) -> CompletionJobOutcome {
    CompletionJobOutcome {
        completion,
        all_required_passed: None,
        gate_results: vec![],
        deferred_logs: vec![],
        push_outcome: Some(push(pushed)),
        labels: None,
        pr,
        gh_auth_recovered: false,
    }
}

/// A clean push marks the session that pushed (by id), not another
/// session of the same issue; with no PR (auto_pr = false) it is `✓ push`.
#[tokio::test]
async fn a_clean_push_marks_only_the_session_that_pushed() {
    let (mut app, completion, older) = two_sessions();
    let pusher = completion.session_id.expect("pusher");
    app.apply_completion_outcome(apply(completion, true, None))
        .await;
    let s = app.pool.get_session(pusher).expect("pusher");
    assert!(s.pushed);
    assert!(!pipeline_stage(s).skipped.contains(&2), "✓ push with no PR");
    assert!(!app.pool.get_session(older).expect("older").pushed);
}

/// A failed or dirty push leaves `pushed` false.
#[tokio::test]
async fn a_failed_push_leaves_pushed_false() {
    let (mut app, completion, _) = two_sessions();
    let pusher = completion.session_id.expect("pusher");
    app.apply_completion_outcome(apply(completion, false, None))
        .await;
    assert!(!app.pool.get_session(pusher).expect("pusher").pushed);
}

/// The branch was pushed, then `gh pr create` failed: the session waits
/// in NeedsPr and the stepper still shows `✓ push`.
#[tokio::test]
async fn needs_pr_after_a_failed_create_shows_push_done() {
    let (mut app, completion, _) = two_sessions();
    let pusher = completion.session_id.expect("pusher");
    let failed = PrPhaseOutcome::Failed {
        error: anyhow::anyhow!("gh: HTTP 502"),
        diff_files: vec![],
    };
    app.apply_completion_outcome(apply(completion, true, Some(failed)))
        .await;
    let s = app.pool.get_session(pusher).expect("pusher");
    assert!(s.pushed);
    assert!(!pipeline_stage(s).skipped.contains(&2), "✓ push");
}
