//! #1844 — a session that changed nothing ends as "completed — no code
//! changes": no push, no PR call, no pending PR. A refusal GitHub repeats
//! for the same input ("No commits between") is never retried.

#![cfg(test)]

use super::App;
use super::completion_kill_tests::{Calls, active, complete, pushes, serving_issue_18};
use super::completion_off_loop_tests::{
    config_with_gate_command, drive_until_applied, make_app_with,
};
use crate::git::MockGitOps;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::github::types::{PendingPrStatus, awaiting_pending_pr};
use crate::session::types::SessionStatus;
use std::sync::Arc;

const NO_COMMITS: &str = "pull request create failed: GraphQL: No commits between main and \
                          maestro/issue-18 (createPullRequest)";

/// A completed #18 session on a worktree, gates `true`, auto-PR on, a
/// signed-in GitHub fake. `git` decides what the worktree holds.
async fn finish_issue_18(
    git: MockGitOps,
    github: MockGitHubClient,
) -> (App, Calls, Calls, uuid::Uuid) {
    let (amends, commits) = (
        Arc::clone(&git.amend_calls),
        Arc::clone(&git.commit_and_push_calls),
    );
    let mut app = make_app_with(config_with_gate_command("true"), git);
    app.config.as_mut().unwrap().github.auto_pr = true;
    app.github_client = Some(Arc::new(github));
    app.gh_auth_ok = true;
    let wt = tempfile::tempdir().unwrap();
    let id = active(
        &mut app,
        18,
        &[SessionStatus::Spawning, SessionStatus::Running],
    );
    complete(&mut app, 18, id, wt.path());
    app.check_completions().await.unwrap();
    drive_until_applied(&mut app).await;
    (app, amends, commits, id)
}

#[tokio::test]
async fn session_with_no_commits_ahead_does_not_push_or_open_pr() {
    // Clean worktree, branch tip equals the base.
    let git = MockGitOps::new()
        .with_commits_ahead(false)
        .with_backup_skips();
    let github = serving_issue_18(MockGitHubClient::new());
    let (app, amends, commits, id) = finish_issue_18(git, github.clone()).await;

    assert_eq!(pushes(&amends, &commits), 0, "nothing to push");
    assert!(github.create_pr_calls().is_empty(), "no PR call");
    assert!(app.pending_prs.is_empty(), "no pending PR");
    let session = app.pool.get_session(id).expect("session");
    assert_eq!(session.status, SessionStatus::Completed, "not failed");
    assert!(!session.pushed, "the push mark stays off");
    let line = app
        .activity_log
        .entries()
        .iter()
        .find(|e| e.session_label == "#18" && e.message.contains("no code changes"))
        .map(|e| e.message.clone());
    let line = line.expect("one line says why nothing was pushed");
    assert!(line.contains("Completed"), "{line}");
    assert!(
        !app.activity_log
            .entries()
            .iter()
            .any(|e| e.message.contains("Pushed to branch")),
        "no push line"
    );
}

#[tokio::test]
async fn session_with_commits_still_pushes_and_opens_pr() {
    let git = MockGitOps::new()
        .with_commits_ahead(true)
        .with_backup_skips();
    let github = serving_issue_18(MockGitHubClient::new());
    let (app, amends, commits, _) = finish_issue_18(git, github.clone()).await;

    assert_eq!(pushes(&amends, &commits), 1, "one push");
    assert_eq!(github.create_pr_calls().len(), 1, "one PR");
    assert!(app.pending_prs.is_empty());
}

#[tokio::test]
async fn no_commits_between_error_is_not_retried() {
    // The first create fails with GitHub's refusal: no retry is queued.
    let git = MockGitOps::new().with_commits_ahead(true);
    let github = serving_issue_18(MockGitHubClient::new());
    github.set_create_pr_error(NO_COMMITS);
    let (mut app, _, _, _) = finish_issue_18(git, github.clone()).await;

    assert_eq!(github.create_pr_calls().len(), 1);
    let p = &app.pending_prs[0];
    assert_eq!(p.status, PendingPrStatus::PermanentlyFailed);
    assert_eq!(p.next_retry_at, None, "no automatic retry");
    app.pending_prs[0].next_retry_at = Some(chrono::Utc::now());
    app.process_pending_pr_retries().await;
    assert_eq!(github.create_pr_calls().len(), 1, "still one call");

    // A queued retry (a state file from an older maestro) stops at the
    // first such refusal instead of trying again.
    let github = serving_issue_18(MockGitHubClient::new());
    github.set_create_pr_error(NO_COMMITS);
    let mut app = make_app_with(config_with_gate_command("true"), MockGitOps::new());
    app.github_client = Some(Arc::new(github.clone()));
    app.state.issue_cache.insert(18, github_issue_18());
    let mut p = awaiting_pending_pr(18);
    p.status = PendingPrStatus::RetryScheduled;
    p.attempt = 1;
    p.next_retry_at = Some(chrono::Utc::now());
    app.pending_prs.push(p);
    app.process_pending_pr_retries().await;
    assert_eq!(github.create_pr_calls().len(), 1);
    let p = &app.pending_prs[0];
    assert_eq!(p.status, PendingPrStatus::PermanentlyFailed);
    assert_eq!(p.next_retry_at, None);
}

fn github_issue_18() -> crate::provider::types::Issue {
    crate::provider::types::Issue {
        number: 18,
        title: "Add a count command".into(),
        body: String::new(),
        labels: vec![],
        state: "open".into(),
        html_url: "https://github.com/owner/repo/issues/18".into(),
        milestone: None,
        assignees: vec![],
    }
}
