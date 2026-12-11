//! #1370 — the completion step marks the issue's session so the team run
//! ledger can tell when the PR step is over and which PR it opened.

#![cfg(test)]

use crate::git::MockGitOps;
use crate::tui::app::App;
use crate::tui::app::auto_pr_phase::PrPhaseOutcome;
use crate::tui::app::completion_job::CompletionJobOutcome;
use crate::tui::app::completion_pipeline::completion_off_loop_tests::{
    config_auto_pr_disabled, enqueue_pending_completion, make_app_with,
};

const ISSUE: u64 = 1370;

/// An app with one active session for `ISSUE`, and the completion that
/// `enqueue_pending_completion` queued for it, taken back out.
fn app_with_session() -> (App, crate::state::types::PendingIssueCompletion) {
    let mut app = make_app_with(config_auto_pr_disabled(), MockGitOps::new());
    enqueue_pending_completion(&mut app, ISSUE, "maestro/issue-1370", "/tmp".into());
    let completion = app.pending_issue_completions.remove(0);
    (app, completion)
}

fn outcome(
    mut completion: crate::state::types::PendingIssueCompletion,
    ci_fix: bool,
    pr: Option<PrPhaseOutcome>,
) -> CompletionJobOutcome {
    completion.is_ci_fix = ci_fix;
    CompletionJobOutcome {
        completion,
        all_required_passed: None,
        gate_results: vec![],
        deferred_logs: vec![],
        push_outcome: None,
        labels: None,
        pr,
        gh_auth_recovered: false,
        killed: false,
    }
}

fn session_pr(app: &mut App) -> (Option<u64>, bool) {
    let s = &app.pool.find_by_issue_mut(ISSUE).expect("session").session;
    (s.pr_number, s.pr_settled)
}

#[tokio::test]
async fn created_pr_is_recorded_and_settled() {
    let (mut app, completion) = app_with_session();
    let pr = PrPhaseOutcome::Created {
        pr_number: 100,
        url: "u".into(),
        branch: "maestro/issue-1370".into(),
        diff_files: vec![],
    };
    app.apply_completion_outcome(outcome(completion, false, Some(pr)))
        .await;
    assert_eq!(session_pr(&mut app), (Some(100), true));
}

#[tokio::test]
async fn existing_pr_is_recorded_and_settled() {
    let (mut app, completion) = app_with_session();
    let pr = PrPhaseOutcome::ExistingPr {
        pr_number: 101,
        url: "u".into(),
        branch: "maestro/issue-1370".into(),
    };
    app.apply_completion_outcome(outcome(completion, false, Some(pr)))
        .await;
    assert_eq!(session_pr(&mut app), (Some(101), true));
}

#[tokio::test]
async fn no_commits_settles_without_a_pr() {
    let (mut app, completion) = app_with_session();
    let pr = PrPhaseOutcome::NoCommits {
        branch: "maestro/issue-1370".into(),
    };
    app.apply_completion_outcome(outcome(completion, false, Some(pr)))
        .await;
    assert_eq!(session_pr(&mut app), (None, true));
}

#[tokio::test]
async fn ci_fix_and_missing_pr_phase_settle_without_a_pr() {
    let (mut app, completion) = app_with_session();
    app.apply_completion_outcome(outcome(completion.clone(), true, None))
        .await;
    assert_eq!(session_pr(&mut app), (None, true), "ci-fix early return");

    let (mut app, completion) = app_with_session();
    app.apply_completion_outcome(outcome(completion, false, None))
        .await;
    assert_eq!(session_pr(&mut app), (None, true), "no pr phase");
}
