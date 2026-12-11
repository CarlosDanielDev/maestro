//! #1816 — a confirmed Kill stops the completion jobs of the killed
//! issue: a job already running skips the push, a job not started yet
//! skips the gates too. Without a Kill the job still pushes.

#![cfg(test)]

use super::App;
use super::completion_off_loop_tests::{
    config_with_gate_command, drive_until_applied, make_app_with,
};
use crate::git::MockGitOps;
use crate::session::transition::TransitionReason;
use crate::session::types::{Session, SessionStatus};
use crate::state::types::PendingIssueCompletion;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Calls = Arc<Mutex<Vec<(std::path::PathBuf, String, String)>>>;

/// A session for `issue` moved into a pool slot along `path`.
fn active(app: &mut App, issue: u64, path: &[SessionStatus]) -> uuid::Uuid {
    let s = Session::new(
        "work".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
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
fn complete(app: &mut App, issue: u64, session: uuid::Uuid, worktree: &Path) {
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
    });
}

/// An app whose gate adds a line to `started` in `marks`, then holds the job for
/// a second; and the mock's two push paths (amend after a WIP backup,
/// plain commit and push).
fn app_with_slow_gate(marks: &Path) -> (App, Calls, Calls) {
    let git = MockGitOps::new();
    let (amends, commits) = (
        Arc::clone(&git.amend_calls),
        Arc::clone(&git.commit_and_push_calls),
    );
    let gate = format!(
        "sh -c 'echo run >> {} && sleep 1'",
        marks.join("started").display()
    );
    (
        make_app_with(config_with_gate_command(&gate), git),
        amends,
        commits,
    )
}

/// Wait until a job's gate is running (bounded at 10 s).
async fn wait_for_gate(marks: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marks.join("started").exists() {
        assert!(Instant::now() < deadline, "the gate never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn pushes(amends: &Calls, commits: &Calls) -> usize {
    amends.lock().unwrap().len() + commits.lock().unwrap().len()
}

/// #18's retrying parent and its running retry, as in the issue's repro.
fn retrying_pair(app: &mut App) -> (uuid::Uuid, uuid::Uuid) {
    use SessionStatus::{Errored, Retrying, Running, Spawning};
    let parent = active(app, 18, &[Spawning, Running, Errored, Retrying]);
    let child = active(app, 18, &[Spawning, Running]);
    app.pool.get_active_mut(child).unwrap().session.retry_count = 1;
    (parent, child)
}

#[tokio::test]
async fn killed_session_inflight_completion_job_does_not_push() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits) = app_with_slow_gate(wt.path());
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());

    app.check_completions().await.unwrap();
    assert_eq!(app.completions_in_flight.len(), 1, "the job is running");
    wait_for_gate(wt.path()).await;
    app.kill_selected_session(parent).await;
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
}

#[tokio::test]
async fn kill_during_retry_cancels_jobs_of_both_sessions() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, amends, commits) = app_with_slow_gate(wt.path());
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
    let (mut app, amends, commits) = app_with_slow_gate(wt.path());
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());

    app.check_completions().await.unwrap();
    drive_until_applied(&mut app).await;

    assert_eq!(pushes(&amends, &commits), 1, "a session not killed pushes");
    assert!(
        app.pool.get_session(parent).is_some_and(|s| s.pushed),
        "the session that pushed is marked"
    );
}
