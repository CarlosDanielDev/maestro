//! #1848: a worktree that cannot be created fails the session before any
//! spawn. maestro never runs an agent in the project root as a fallback.

use std::path::Path;
use std::process::Command;

use tokio::sync::mpsc;

use super::SessionPool;
use super::tests::make_session;
use crate::session::types::SessionStatus;
use crate::session::worktree::{GitWorktreeManager, MockWorktreeManager, WorktreeManager};

fn failing_pool(max: usize) -> SessionPool {
    let (tx, _rx) = mpsc::unbounded_channel();
    let worktrees = MockWorktreeManager::new();
    worktrees.set_create_error(true);
    SessionPool::new(max, Box::new(worktrees), tx)
}

#[test]
fn worktree_create_failure_never_runs_in_project_root() {
    let mut pool = failing_pool(2);
    let mut session = make_session("probe");
    session.issue_number = Some(7);
    let id = session.id;
    pool.enqueue(session);

    assert!(pool.try_promote().is_empty(), "nothing may be spawned");
    assert!(pool.get_active(id).is_none(), "no runnable session in cwd");
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.queued_count(), 0, "not retried from the queue");
    let session = pool.get_session(id).expect("the session stays visible");
    assert_eq!(session.status, SessionStatus::Errored);
    assert!(
        session
            .activity_log
            .iter()
            .any(|e| e.message.contains("mock: create error")),
        "the git error is in the session log"
    );
    let failures = pool.take_start_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].0, id);
    assert!(failures[0].1.contains("mock: create error"), "{failures:?}");
}

#[test]
fn interaction_worktree_failure_registers_no_session() {
    let mut pool = failing_pool(2);
    let created =
        pool.create_interaction_session(9, false, "opus".into(), "orchestrator".into(), None);

    let err = created.expect_err("no chat may run in the project root");
    assert!(err.to_string().contains("mock: create error"), "{err:#}");
    assert_eq!(pool.interaction_count(), 0);
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git must be on PATH")
        .status
        .success();
    assert!(ok, "git {args:?}");
}

/// A repo whose post-checkout hook fails, so `git worktree add` exits 1
/// after it made the worktree.
fn repo_with_failing_hook() -> tempfile::TempDir {
    let repo = tempfile::tempdir().expect("tempdir");
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.email", "ci@example.com"],
        &["config", "user.name", "CI"],
        &["commit", "-q", "--allow-empty", "-m", "init"],
        &["config", "core.hooksPath", "hooks"],
    ] {
        git(repo.path(), args);
    }
    std::fs::create_dir_all(repo.path().join("hooks")).expect("hooks dir");
    let hook = repo.path().join("hooks/post-checkout");
    std::fs::write(&hook, "#!/bin/sh\necho hook-1848-failed >&2\nexit 1\n").expect("hook");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    repo
}

/// Re-run after fixing the cause works: a failed add leaves no half-made
/// worktree behind.
#[test]
fn failed_worktree_add_is_rolled_back_so_a_rerun_works() {
    let repo = repo_with_failing_hook();
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());

    let err = worktrees
        .create("issue-1")
        .expect_err("the hook fails the add");
    assert!(err.to_string().contains("hook-1848-failed"), "{err:#}");
    assert!(
        !worktrees.exists("issue-1"),
        "no half-made worktree is left"
    );

    std::fs::remove_file(repo.path().join("hooks/post-checkout")).expect("fix the cause");
    let path = worktrees.create("issue-1").expect("re-run works");
    assert!(path.join(".git").exists());
}

/// The rollback only removes what the failed call made: a worktree that
/// was already there (kept work from an earlier session) is never touched.
#[test]
fn failed_worktree_add_never_removes_a_worktree_it_did_not_make() {
    let repo = repo_with_failing_hook();
    git(repo.path(), &["config", "core.hooksPath", "no-hooks"]);
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());
    let dir = worktrees
        .create("issue-2")
        .expect("earlier session's worktree");
    std::fs::write(dir.join("keep.txt"), "uncommitted work").expect("file");

    assert!(worktrees.create("issue-2").is_err(), "the path is taken");
    assert!(dir.join("keep.txt").exists(), "earlier work must stay");
}

/// Fix round 1: git's stderr becomes one clean line.
fn assert_one_line(text: &str) {
    assert!(!text.contains('\n'), "one line, got: {text:?}");
    assert_eq!(text, text.trim(), "no stray whitespace: {text:?}");
}

/// Outside a git repo the user is told why and what to do, not git's
/// raw "not a git repository".
#[test]
fn create_outside_a_git_repo_says_run_inside_a_git_repository() {
    let dir = tempfile::tempdir().expect("tempdir");
    let worktrees = GitWorktreeManager::new(dir.path().to_path_buf());

    let err = worktrees
        .create("issue-3")
        .expect_err("no repo")
        .to_string();
    assert!(
        err.contains("maestro runs every agent in a git worktree"),
        "{err}"
    );
    assert!(err.contains("run this inside a git repository"), "{err}");
    assert_one_line(&err);
}

/// A worktree already on disk with no recorded path (FailedGates kept it,
/// #1751 kept unsaved work, a chat wipe still running): the error names
/// the path and the next step.
#[test]
fn create_on_a_kept_worktree_names_the_path_and_next_step() {
    let repo = repo_with_failing_hook();
    git(repo.path(), &["config", "core.hooksPath", "no-hooks"]);
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());
    let dir = worktrees.create("issue-4").expect("kept worktree");

    let err = worktrees.create("issue-4").expect_err("taken").to_string();
    assert!(err.contains(&dir.display().to_string()), "{err}");
    assert!(err.contains("git worktree remove"), "{err}");
    assert_one_line(&err);
}

/// A failing hook's multi-line stderr is one line in the error.
#[test]
fn hook_failure_error_is_one_line() {
    let repo = repo_with_failing_hook();
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());

    let err = worktrees.create("issue-6").expect_err("hook").to_string();
    assert!(err.contains("hook-1848-failed"), "{err}");
    assert_one_line(&err);
}

/// Whatever the manager returns, the session log and the activity-log
/// line are one line.
struct MultiLineFailure;

impl WorktreeManager for MultiLineFailure {
    fn create(&self, _slug: &str) -> anyhow::Result<std::path::PathBuf> {
        anyhow::bail!("git worktree add failed: Preparing worktree\nfatal: boom\n")
    }
    fn remove(&self, _slug: &str) -> anyhow::Result<()> {
        Ok(())
    }
    fn exists(&self, _slug: &str) -> bool {
        false
    }
}

#[test]
fn start_failure_text_is_one_line() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut pool = SessionPool::new(1, Box::new(MultiLineFailure), tx);
    let session = make_session("probe");
    let id = session.id;
    pool.enqueue(session);
    pool.try_promote();

    let failures = pool.take_start_failures();
    assert!(failures[0].1.contains("fatal: boom"), "{failures:?}");
    assert_one_line(&failures[0].1);
    let session = pool.get_session(id).expect("session");
    let logged = &session.activity_log;
    assert!(logged.iter().any(|e| e.message.contains("fatal: boom")));
    for entry in logged {
        assert!(!entry.message.contains('\n'), "{:?}", entry.message);
    }
}
