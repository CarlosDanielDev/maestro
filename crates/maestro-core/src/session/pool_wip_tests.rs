//! #1746: a session end never leaves uncommitted work behind and never
//! pushes it: the work becomes a local WIP commit on a kept branch, or the
//! worktree stays when that commit fails. The user is told either way.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use uuid::Uuid;

use super::{
    CountingWorktrees, branch_exists, git, kill_and_finalize, repo, running_in, running_with,
};
use crate::session::pool::SessionPool;
use crate::session::types::SessionStatus;
use crate::session::worktree::{GitWorktreeManager, WorktreeManager};
use crate::work::wip_save::WipSave;

/// #1746: as [`repo`], plus a bare `origin` a push can reach offline.
fn repo_with_origin() -> (tempfile::TempDir, PathBuf) {
    let repo = repo();
    let origin = repo.path().join(".git").join("origin.git");
    assert!(git(
        repo.path(),
        &["init", "-q", "--bare", ".git/origin.git"]
    ));
    let url = origin.to_string_lossy().to_string();
    assert!(git(repo.path(), &["remote", "add", "origin", &url]));
    (repo, origin)
}

/// Whether the session's activity log has a line containing `text`.
fn logged(pool: &SessionPool, id: Uuid, text: &str) -> bool {
    let session = pool.get_session(id).expect("session");
    session
        .activity_log
        .iter()
        .any(|e| e.message.contains(text))
}

/// End a dirty session in `status` and check its work stays local only:
/// a WIP commit on the kept branch, nothing on origin, and the user told.
fn ends_with_local_wip(issue: u64, status: SessionStatus) {
    let (repo, origin) = repo_with_origin();
    let (mut pool, id, worktree) = running_in(repo.path(), issue);
    std::fs::write(worktree.join("work.txt"), "agent work\n").expect("write");
    if status == SessionStatus::Killed {
        kill_and_finalize(&mut pool, id);
    } else {
        pool.get_active_mut(id).expect("active").session.status = status;
        assert!(pool.finalize(id), "{status:?} is finalized");
    }

    let branch = format!("maestro/issue-{issue}");
    let file = format!("{branch}:work.txt");
    assert!(
        git(repo.path(), &["cat-file", "-e", &file]),
        "{status:?}: local WIP commit"
    );
    assert!(
        branch_exists(repo.path(), &branch),
        "{status:?}: branch kept"
    );
    assert!(
        !branch_exists(&origin, &branch),
        "{status:?}: nothing pushed"
    );
    let saved = format!("saved 1 uncommitted file locally on {branch}, not pushed");
    assert!(
        logged(&pool, id, &saved),
        "{status:?}: the session log says so"
    );
    let notices = pool.take_wip_notices();
    assert!(
        notices
            .iter()
            .any(|n| n.text.starts_with(&saved) && !n.kept),
        "{status:?}: the app activity log gets it too: {notices:?}"
    );
}

#[test]
fn killed_session_end_commits_wip_locally_never_pushes() {
    ends_with_local_wip(1746, SessionStatus::Killed);
}

#[test]
fn failed_gates_session_end_commits_wip_locally_never_pushes() {
    ends_with_local_wip(1749, SessionStatus::FailedGates);
}

#[test]
fn completed_session_end_commits_wip_locally_never_pushes() {
    ends_with_local_wip(1753, SessionStatus::Completed);
}

#[test]
fn errored_session_end_commits_wip_locally_never_pushes() {
    ends_with_local_wip(1750, SessionStatus::Errored);
}

#[test]
fn session_end_keeps_the_worktree_when_work_cannot_be_saved() {
    let repo = repo();
    let hooks = repo.path().join(".git").join("refuse-hooks");
    std::fs::create_dir_all(&hooks).expect("mkdir");
    let hook = hooks.join("pre-commit");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").expect("hook");
    assert!(
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&hook)
            .status()
            .expect("chmod")
            .success()
    );
    let path = hooks.to_string_lossy().to_string();
    assert!(git(repo.path(), &["config", "core.hooksPath", &path]));
    let (mut pool, id, worktree) = running_in(repo.path(), 1747);
    std::fs::write(worktree.join("work.txt"), "agent work\n").expect("write");

    kill_and_finalize(&mut pool, id);

    let kept = std::fs::read_to_string(worktree.join("work.txt")).expect("kept");
    assert_eq!(
        kept, "agent work\n",
        "the commit failed: the worktree must stay"
    );
    let line = format!("kept worktree {}: could not save (", worktree.display());
    assert!(logged(&pool, id, &line), "the session log says why");
    let notices = pool.take_wip_notices();
    assert!(
        notices.iter().any(|n| n.text.starts_with(&line) && n.kept),
        "the app activity log gets it too: {notices:?}"
    );
}

/// Real git worktrees whose work never saves, counting `remove` calls.
struct UnsavableWorktrees(CountingWorktrees);

impl WorktreeManager for UnsavableWorktrees {
    fn create(&self, slug: &str) -> anyhow::Result<PathBuf> {
        self.0.create(slug)
    }
    fn remove(&self, slug: &str) -> anyhow::Result<()> {
        self.0.remove(slug)
    }
    fn exists(&self, slug: &str) -> bool {
        self.0.exists(slug)
    }
    fn save_wip(&self, _slug: &str, _issue: u64) -> Result<WipSave, String> {
        Err("push refused".into())
    }
}

#[test]
fn session_end_never_tears_down_a_worktree_it_could_not_save() {
    let repo = repo();
    let removes = Arc::new(AtomicUsize::new(0));
    let git = GitWorktreeManager::new(repo.path().to_path_buf());
    let counting = CountingWorktrees {
        git,
        removes: Arc::clone(&removes),
    };
    let worktrees = Box::new(UnsavableWorktrees(counting));
    let (mut pool, id, worktree) = running_with(worktrees, 1748);

    kill_and_finalize(&mut pool, id);

    assert_eq!(removes.load(Ordering::SeqCst), 0, "teardown is skipped");
    assert!(worktree.exists());
    assert!(logged(&pool, id, "could not save (push refused)"));
}

/// App exit (#1266) does not end a running session: it is paused for
/// `maestro resume`, its uncommitted work stays in its worktree, and the
/// resumed session comes back to that same worktree with the work in it.
#[test]
fn exit_pauses_a_dirty_session_and_resume_returns_to_its_worktree() {
    let repo = repo();
    let (mut pool, id, worktree) = running_in(repo.path(), 1751);
    std::fs::write(worktree.join("work.txt"), "agent work\n").expect("write");

    assert_eq!(pool.pause_for_exit(), 1, "the running session is paused");

    let paused = pool.get_session(id).expect("session").clone();
    assert_eq!(paused.status, SessionStatus::Paused, "not ended");
    assert!(
        pool.take_wip_notices().is_empty(),
        "nothing ended, nothing saved"
    );
    let mut resumed = paused;
    resumed.status = SessionStatus::Queued;
    resumed.worktree_path = Some(worktree.clone());
    drop(pool);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let git = GitWorktreeManager::new(repo.path().to_path_buf());
    let mut next = SessionPool::new(3, Box::new(git), tx);
    let resumed_id = resumed.id;
    next.enqueue(resumed);
    assert_eq!(next.try_promote(), vec![resumed_id]);

    let back = next.get_active(resumed_id).expect("promoted");
    assert_eq!(back.worktree_path.as_deref(), Some(worktree.as_path()));
    let work = std::fs::read_to_string(worktree.join("work.txt")).expect("kept");
    assert_eq!(work, "agent work\n", "the work is still there");
}

/// A new run of the same issue starts on the kept branch whose HEAD is the
/// local WIP commit. The pipeline folds it into its push, so the user is
/// told before that happens: session log and activity log.
#[test]
fn a_run_on_a_branch_with_a_local_wip_commit_says_it_will_be_pushed() {
    let repo = repo();
    let (mut pool, id, worktree) = running_in(repo.path(), 1752);
    std::fs::write(worktree.join("work.txt"), "agent work\n").expect("write");
    kill_and_finalize(&mut pool, id);
    assert!(!worktree.exists(), "setup: the killed worktree is gone");
    let _ = pool.take_wip_notices();

    let next = crate::session::types::Session::new(
        "again".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(1752),
        None,
    );
    let next_id = next.id;
    pool.enqueue(next);
    assert_eq!(pool.try_promote(), vec![next_id]);

    let line = "this branch has a local WIP commit from an earlier session; \
                it will be included when this run pushes";
    assert!(logged(&pool, next_id, line), "the session log says so");
    let notices = pool.take_wip_notices();
    assert!(
        notices
            .iter()
            .any(|n| n.text == line && n.issue == Some(1752)),
        "the activity log gets it too: {notices:?}"
    );
}
