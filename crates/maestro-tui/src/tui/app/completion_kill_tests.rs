//! #1816 — a confirmed Kill stops the completion jobs of the killed
//! issue: a job already running skips the push, a job not started yet
//! skips the gates too. Without a Kill the job still pushes.

#![cfg(test)]

use super::App;
use super::completion_off_loop_tests::{
    config_with_gate_command, drive_until_applied, make_app_with,
};
use crate::git::MockGitOps;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::types::Issue;
use crate::session::transition::TransitionReason;
use crate::session::types::{Session, SessionStatus};
use crate::state::types::PendingIssueCompletion;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) type Calls = Arc<Mutex<Vec<(std::path::PathBuf, String, String)>>>;

/// A session for `issue` moved into a pool slot along `path`.
pub(super) fn active(app: &mut App, issue: u64, path: &[SessionStatus]) -> uuid::Uuid {
    active_in(app, issue, path, None)
}

/// Like [`active`], but the session resumes in `worktree` when given. A
/// second live session of one issue must do so: the pool refuses to create
/// a worktree twice for the same slug (#1848), so it would stay queued.
pub(super) fn active_in(
    app: &mut App,
    issue: u64,
    path: &[SessionStatus],
    worktree: Option<std::path::PathBuf>,
) -> uuid::Uuid {
    let mut s = Session::new(
        "work".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
    s.worktree_path = worktree;
    let id = s.id;
    app.pool.enqueue(s);
    assert!(app.pool.try_promote().contains(&id), "promoted");
    let managed = app.pool.get_active_mut(id).expect("active");
    for &to in path {
        (managed.session)
            .transition_to(to, TransitionReason::Spawned)
            .expect("transition");
    }
    id
}

/// A successful completion of `session` on `worktree`: it runs the gate,
/// then pushes `maestro/issue-<issue>`.
pub(super) fn complete(app: &mut App, issue: u64, session: uuid::Uuid, worktree: &Path) {
    app.pending_issue_completions.push(PendingIssueCompletion {
        issue_number: issue,
        issue_numbers: vec![issue],
        success: true,
        cost_usd: 0.0,
        files_touched: vec![],
        worktree_branch: Some(format!("maestro/issue-{issue}")),
        worktree_path: Some(worktree.to_path_buf()),
        is_ci_fix: false,
        session_id: Some(session),
        killed_by_user: false,
    });
}

/// An app whose gate adds a line to `started` in `marks`, then holds the job for
/// a second; the mock's two push paths (amend after a WIP backup, plain
/// commit and push); and a signed-in GitHub fake that records label and
/// PR calls.
pub(super) fn app_with_slow_gate(marks: &Path) -> (App, Calls, Calls, MockGitHubClient) {
    let git = MockGitOps::new().with_commits_ahead(true);
    let (amends, commits) = (
        Arc::clone(&git.amend_calls),
        Arc::clone(&git.commit_and_push_calls),
    );
    let gate = format!(
        "sh -c 'echo run >> {} && sleep 1'",
        marks.join("started").display()
    );
    let mut app = make_app_with(config_with_gate_command(&gate), git);
    app.config.as_mut().unwrap().github.auto_pr = true;
    let github = serving_issue_18(MockGitHubClient::new());
    app.github_client = Some(Arc::new(github.clone()));
    app.gh_auth_ok = true;
    (app, amends, commits, github)
}

/// `github` serves #18 and opens PR #1816 when asked.
pub(super) fn serving_issue_18(github: MockGitHubClient) -> MockGitHubClient {
    github.set_issues(vec![Issue {
        number: 18,
        title: "Add a count command".into(),
        body: String::new(),
        labels: vec![],
        state: "open".into(),
        html_url: "https://github.com/owner/repo/issues/18".into(),
        milestone: None,
        assignees: vec![],
    }]);
    github.set_create_pr_response(1816);
    github
}

/// Every GitHub write the fake recorded: label adds and removes, PRs.
pub(super) fn github_writes(github: &MockGitHubClient) -> usize {
    github.add_label_calls().len()
        + github.remove_label_calls().len()
        + github.create_pr_calls().len()
}

/// Wait until a job's gate is running (bounded at 10 s).
async fn wait_for_gate(marks: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marks.join("started").exists() {
        assert!(Instant::now() < deadline, "the gate never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

pub(super) fn pushes(amends: &Calls, commits: &Calls) -> usize {
    amends.lock().unwrap().len() + commits.lock().unwrap().len()
}

/// #18's retrying parent and its running retry, as in the issue's repro.
pub(super) fn retrying_pair(app: &mut App) -> (uuid::Uuid, uuid::Uuid) {
    use SessionStatus::{Errored, Retrying, Running, Spawning};
    let parent = active(app, 18, &[Spawning, Running, Errored, Retrying]);
    let child = active(app, 18, &[Spawning, Running]);
    app.pool.get_active_mut(child).unwrap().session.retry_count = 1;
    (parent, child)
}

#[tokio::test]
async fn killed_session_inflight_completion_job_does_not_push() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, github) = app_with_slow_gate(wt.path());
    let (parent, child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());
    complete(&mut app, 18, child, wt.path());

    app.check_completions().await.unwrap();
    assert_eq!(app.completions_in_flight.len(), 1, "the job is running");
    wait_for_gate(wt.path()).await;
    // Kill the parent: its retry stops with it, and so does its job.
    app.kill_selected_session(parent).await;
    for _ in 0..2 {
        drive_until_applied(&mut app).await;
        app.check_completions().await.unwrap();
    }
    drive_until_applied(&mut app).await;

    assert_eq!(
        pushes(&amends, &commits),
        0,
        "nothing pushed for a killed session"
    );
    assert!(
        !app.pool.get_session(parent).is_some_and(|s| s.pushed),
        "a stopped job marks nothing pushed"
    );
    assert_eq!(github_writes(&github), 0, "no label or PR call either");
}

#[tokio::test]
async fn kill_during_labels_opens_no_pr() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, _) = app_with_slow_gate(wt.path());
    let github = serving_issue_18(MockGitHubClient::new().with_add_label_delay(1));
    app.github_client = Some(Arc::new(github.clone()));
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());

    app.check_completions().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while pushes(&amends, &commits) == 0 {
        assert!(Instant::now() < deadline, "the job never pushed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Past the push: the job now waits on the slow label call. Kill now.
    tokio::time::sleep(Duration::from_millis(200)).await;
    app.kill_selected_session(parent).await;
    drive_until_applied(&mut app).await;

    assert!(
        !github.add_label_calls().is_empty(),
        "the Kill came during labels"
    );
    assert!(github.create_pr_calls().is_empty(), "no PR after the Kill");
}

#[tokio::test]
async fn kill_during_retry_cancels_jobs_of_both_sessions() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, github) = app_with_slow_gate(wt.path());
    let (parent, child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());
    complete(&mut app, 18, child, wt.path());

    app.check_completions().await.unwrap();
    assert_eq!(app.completions_in_flight.len(), 1, "parent's job runs");
    assert_eq!(app.pending_issue_completions.len(), 1, "child's job waits");
    wait_for_gate(wt.path()).await;
    app.kill_selected_session(child).await;
    for _ in 0..2 {
        drive_until_applied(&mut app).await;
        app.check_completions().await.unwrap();
    }
    drive_until_applied(&mut app).await;

    assert!(app.pending_issue_completions.is_empty(), "both jobs ended");
    assert_eq!(pushes(&amends, &commits), 0, "no push for either session");
    assert_eq!(github_writes(&github), 0, "no label or PR call");
    let gates_after_kill = (app.activity_log.entries().iter())
        .filter(|e| e.message.starts_with("Gate ["))
        .count();
    assert_eq!(gates_after_kill, 0, "no gate result applied after the Kill");
    let runs = std::fs::read_to_string(wt.path().join("started")).unwrap();
    assert_eq!(runs.lines().count(), 1, "the child's gate never started");
}

#[tokio::test]
async fn completion_job_without_kill_still_pushes() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, github) = app_with_slow_gate(wt.path());
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());

    app.check_completions().await.unwrap();
    drive_until_applied(&mut app).await;

    assert_eq!(pushes(&amends, &commits), 1, "a session not killed pushes");
    assert!(
        app.pool.get_session(parent).is_some_and(|s| s.pushed),
        "the session that pushed is marked"
    );
    assert!(!github.add_label_calls().is_empty(), "labels still run");
    let log: Vec<_> = (app.activity_log.entries().iter())
        .map(|e| e.message.clone())
        .collect();
    assert_eq!(
        github.create_pr_calls().len(),
        1,
        "the PR is still opened: {log:?}"
    );
}

/// A unified #18 + #14 completion of the parent: the Kill lands after the
/// push, while the first label call (on #18) is held. #14 gets no label
/// write, no PR is opened, and the parent is not marked pushed.
#[tokio::test]
async fn kill_after_push_before_pr_makes_no_pr_or_label_writes() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, _) = app_with_slow_gate(wt.path());
    let github = serving_issue_18(MockGitHubClient::new().with_add_label_delay(1));
    app.github_client = Some(Arc::new(github.clone()));
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());
    app.pending_issue_completions[0].issue_numbers = vec![18, 14];

    app.check_completions().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while pushes(&amends, &commits) == 0 {
        assert!(Instant::now() < deadline, "the job never pushed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Past the push: the job now waits on #18's first label call.
    tokio::time::sleep(Duration::from_millis(200)).await;
    app.kill_selected_session(parent).await;
    drive_until_applied(&mut app).await;

    let on_14 = (github
        .add_label_calls()
        .iter()
        .chain(&github.remove_label_calls()))
    .filter(|(issue, _)| *issue == 14)
    .count();
    assert_eq!(on_14, 0, "no label write after the Kill");
    assert!(
        (app.activity_log.entries().iter())
            .any(|e| e.message == "Completion stopped by Kill after the push: pushed, no PR"),
        "the log says the push happened before the Kill"
    );
    assert!(github.create_pr_calls().is_empty(), "no PR after the Kill");
    assert!(
        !app.pool.get_session(parent).is_some_and(|s| s.pushed),
        "a stopped job marks nothing pushed"
    );
}

/// A Kill stops only the sessions it ended: a live CI-fix session of
/// #18 (not a retry of the killed one) still completes and pushes.
#[tokio::test]
async fn kill_leaves_other_sessions_of_the_issue_alone() {
    use SessionStatus::{Running, Spawning};
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits, _) = app_with_slow_gate(wt.path());
    let killed = active(&mut app, 18, &[Spawning, Running]);
    // The mock worktree manager hands out `/tmp/mock-worktrees/<slug>`.
    let shared = Some(std::path::PathBuf::from("/tmp/mock-worktrees/issue-18"));
    let other = active_in(&mut app, 18, &[Spawning, Running], shared);
    complete(&mut app, 18, other, wt.path());
    app.pending_issue_completions[0].is_ci_fix = true;

    app.kill_selected_session(killed).await;
    assert!(
        app.pool
            .get_session(other)
            .is_some_and(|s| !s.status.is_terminal()),
        "the Kill did not stop the other session"
    );
    app.check_completions().await.unwrap();
    drive_until_applied(&mut app).await;

    assert_eq!(
        pushes(&amends, &commits),
        1,
        "the other session still pushes"
    );
}

/// The job's last Kill check passed and its `create_pr` failed, so its
/// outcome asks for a PR retry. The Kill lands before that outcome is
/// applied: apply must treat it as killed (no PR retry, no push mark).
#[tokio::test]
async fn kill_just_before_create_pr_opens_no_pr_and_no_retry() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, _, _, github) = app_with_slow_gate(wt.path());
    github.set_create_pr_error("mock: network down");
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());

    app.check_completions().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.completion_jobs.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "the job never finished");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    app.kill_selected_session(parent).await;
    drive_until_applied(&mut app).await;

    assert!(
        app.pending_prs.is_empty(),
        "no PR retry for a killed session"
    );
    assert!(
        !app.pool.get_session(parent).is_some_and(|s| s.pushed),
        "a killed session is not marked pushed"
    );
}
