//! #1456: the kill dialog says what Kill really does to the worktree. The
//! session runs in a real git worktree, so the test reads the dialog, kills
//! through the real keys and checks the teardown against what it said.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use tempfile::TempDir;

use crate::session::transition::TransitionReason;
use crate::session::types::{Session, SessionStatus};
use crate::session::worktree::GitWorktreeManager;
use crate::state::store::StateStore;
use crate::tui::app::{App, TuiMode};
use crate::tui::input_handler::handle_key;

#[path = "kill_confirm_needs_pr_tests.rs"]
mod needs_pr;
#[path = "kill_confirm_queued_tests.rs"]
mod queued;

fn git(dir: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git must be on PATH")
        .status
        .success()
}

/// A git repo with one commit on `main`.
fn repo() -> TempDir {
    let repo = tempfile::tempdir().unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.email", "ci@example.com"],
        &["config", "user.name", "CI"],
        &["commit", "-q", "--allow-empty", "-m", "init"],
        &["init", "-q", "--bare", ".git/origin.git"], // #1746: proves nothing is pushed
    ] {
        assert!(git(repo.path(), args), "git {args:?}");
    }
    let origin = repo.path().join(".git/origin.git").display().to_string();
    assert!(git(repo.path(), &["remote", "add", "origin", &origin]));
    repo
}

/// The Overview with one running session for `issue` in a real worktree.
fn running_in(repo: &Path, issue: u64) -> (App, uuid::Uuid, PathBuf) {
    let store = StateStore::new(repo.join("state-1456.json"));
    let worktrees = Box::new(GitWorktreeManager::new(repo.to_path_buf()));
    let mut app = App::new(store, 3, worktrees, "bypassPermissions".into(), vec![]);
    app.tui_mode = TuiMode::Dashboard;
    let session = Session::new(
        "probe".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
    let id = session.id;
    app.pool.enqueue(session);
    let _ = app.pool.try_promote();
    let managed = app.pool.get_active_mut(id).unwrap();
    let worktree = managed.worktree_path.clone().expect("a real worktree");
    for (to, why) in [
        (SessionStatus::Spawning, TransitionReason::Promoted),
        (SessionStatus::Running, TransitionReason::Spawned),
    ] {
        managed.session.transition_to(to, why).unwrap();
    }
    (app, id, worktree)
}

async fn press(app: &mut App, code: KeyCode) {
    let _ = handle_key(app, KeyEvent::new(code, KeyModifiers::NONE)).await;
}

fn draw(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    format!("{}", terminal.backend())
}

#[tokio::test]
async fn kill_dialog_tells_the_truth_about_worktrees() {
    let repo = repo();
    let (mut app, id, worktree) = running_in(repo.path(), 1456);
    std::fs::write(worktree.join("work.txt"), "uncommitted").unwrap();

    press(&mut app, KeyCode::Char('X')).await;
    assert!(matches!(app.tui_mode, TuiMode::ConfirmKill(_)));
    let out = draw(&mut app);
    assert!(
        out.contains("gone   the worktree "),
        "Kill deletes it:\n{out}"
    );
    assert!(
        out.contains("kept   branch maestro/issue-1456, with the WIP commit")
            && out.contains("kept   1 uncommitted file, saved locally, not pushed")
            && out.contains("lost   the turn in progress"),
        "#1746: the uncommitted file is saved locally, not lost:\n{out}"
    );
    assert!(
        !out.contains("kept   the worktree"),
        "the worktree is never promised as kept:\n{out}"
    );

    for c in "1456".chars() {
        press(&mut app, KeyCode::Char(c)).await;
    }
    press(&mut app, KeyCode::Enter).await;
    let status = app.pool.get_session(id).map(|s| s.status);
    assert_eq!(status, Some(SessionStatus::Killed));
    app.check_completions().await.unwrap();

    // What the dialog said is what happened.
    assert!(!worktree.exists(), "the worktree is deleted");
    let wip = ["cat-file", "-e", "maestro/issue-1456:work.txt"];
    assert!(git(repo.path(), &wip), "kept on the branch");
    let origin = ["ls-remote", "--exit-code", "origin", "maestro/issue-1456"];
    assert!(!git(repo.path(), &origin), "#1746: nothing is pushed");
}

/// A clean worktree has nothing uncommitted to lose: no count is shown.
#[tokio::test]
async fn kill_dialog_on_a_clean_worktree_counts_no_files() {
    let repo = repo();
    let (mut app, _id, _worktree) = running_in(repo.path(), 1457);
    press(&mut app, KeyCode::Char('X')).await;
    let out = draw(&mut app);
    assert!(out.contains("lost   the turn in progress"), "{out}");
    assert!(!out.contains("uncommitted"), "{out}");
    assert!(!out.contains("ignored"), "no ignored file, no row:\n{out}");
    assert!(out.contains("gone   the worktree"), "{out}");
}

/// Git cannot read the worktree (the path is gone): the dialog still warns,
/// with the count unknown. #1746: any such files are saved locally (or the
/// worktree stays), and the branch row says it is kept with any WIP commit.
#[tokio::test]
async fn kill_dialog_with_an_unreadable_worktree_says_unknown() {
    let repo = repo();
    let (mut app, id, _worktree) = running_in(repo.path(), 1458);
    let managed = app.pool.get_active_mut(id).unwrap();
    // The teardown path shape, but gone from disk: git cannot read it.
    let gone = repo.path().join("moved/.maestro/worktrees/issue-1458");
    managed.worktree_path = Some(gone);
    press(&mut app, KeyCode::Char('X')).await;
    let out = draw(&mut app);
    assert!(
        out.contains("kept   any uncommitted files (count unknown), saved locally")
            && out.contains("lost   the turn in progress"),
        "{out}"
    );
    assert!(out.contains("gone   the worktree"), "{out}");
    // #1469: git cannot count the unpushed commits either, and teardown
    // keeps a branch it cannot count: never "the branch goes".
    assert!(!out.contains("and branch"), "{out}");
    assert!(
        out.contains("kept   branch maestro/issue-1458 if it has unpushed commits"),
        "{out}"
    );
}

/// #1469: a session that committed but never pushed. The dialog says the
/// worktree goes and the branch is kept, and the real teardown agrees.
#[tokio::test]
async fn kill_dialog_keeps_a_branch_with_unpushed_commits() {
    let repo = repo();
    let (mut app, _id, worktree) = running_in(repo.path(), 1461);
    assert!(git(
        &worktree,
        &["commit", "-q", "--allow-empty", "-m", "work"]
    ));

    press(&mut app, KeyCode::Char('X')).await;
    let out = draw(&mut app);
    assert!(
        !out.contains("and branch"),
        "the branch is not deleted:\n{out}"
    );
    assert!(out.contains("gone   the worktree"), "{out}");
    assert!(
        out.contains("kept   branch maestro/issue-1461, 1 unpushed commit"),
        "the dialog says the branch and its commit stay:\n{out}"
    );

    for c in "1461".chars() {
        press(&mut app, KeyCode::Char(c)).await;
    }
    press(&mut app, KeyCode::Enter).await;
    app.check_completions().await.unwrap();

    assert!(!worktree.exists(), "the worktree is deleted");
    assert!(
        git(
            repo.path(),
            &["rev-parse", "--verify", "-q", "maestro/issue-1461"]
        ),
        "the branch with the unpushed commit is kept"
    );
}

/// Judge (#1468): an interaction whose worktree failed runs in `.`, the
/// main checkout. Teardown removes `.maestro/worktrees/<slug>` only, so the
/// dialog must not say a worktree goes, nor count the checkout's files.
#[tokio::test]
async fn kill_dialog_in_the_main_checkout_promises_no_worktree_loss() {
    let repo = repo();
    let (mut app, id, _worktree) = running_in(repo.path(), 1459);
    app.pool.get_active_mut(id).unwrap().worktree_path = Some(PathBuf::from("."));
    press(&mut app, KeyCode::Char('X')).await;
    assert!(matches!(app.tui_mode, TuiMode::ConfirmKill(_)));
    let out = draw(&mut app);
    assert!(!out.contains("gone "), "no worktree goes:\n{out}");
    assert!(
        !out.contains("uncommitted"),
        "the checkout loses nothing:\n{out}"
    );
    assert!(out.contains("lost   the turn in progress"), "{out}");
}

/// Judge (#1468): `Errored` has no `Killed` transition, so Kill would do
/// nothing and teardown keeps the worktree. `X` says so and opens no
/// dialog that promises a deletion.
#[tokio::test]
async fn kill_on_an_errored_session_says_nothing_changes() {
    let repo = repo();
    let (mut app, id, worktree) = running_in(repo.path(), 1460);
    let managed = app.pool.get_active_mut(id).unwrap();
    managed
        .session
        .transition_to(SessionStatus::Errored, TransitionReason::StreamError)
        .unwrap();
    press(&mut app, KeyCode::Char('X')).await;
    assert!(
        !matches!(app.tui_mode, TuiMode::ConfirmKill(_)),
        "no kill dialog for a session Kill cannot end"
    );
    let out = draw(&mut app);
    assert!(out.contains("Kill cannot stop it"), "{out}");

    app.check_completions().await.unwrap();
    let status = app.pool.get_session(id).map(|s| s.status);
    assert_eq!(status, Some(SessionStatus::Errored));
    assert!(worktree.exists(), "teardown keeps an errored worktree");
}

/// #1471: a git that never answers. The count gives up at the timeout, the
/// dialog still opens and warns with the count unknown. The slow runner is
/// `git hash-object` on a FIFO no one writes to: its `open` blocks until
/// git is killed (closing its stdin does not free it), so the test needs
/// no sleep.
#[cfg(unix)]
#[tokio::test]
async fn kill_count_times_out() {
    let repo = repo();
    let (mut app, id, _worktree) = running_in(repo.path(), 1471);
    let fifo = repo.path().join("never-written-1471");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success(), "mkfifo");
    let started = Instant::now();
    app.open_kill_confirm_counting(id, |worktree| {
        let mut slow = Command::new("git");
        slow.arg("hash-object")
            .arg(&fifo)
            .current_dir(worktree)
            .stdin(Stdio::null());
        super::count_status_within(slow, Duration::from_millis(50))
    });
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the dialog does not wait for git"
    );
    assert!(matches!(app.tui_mode, TuiMode::ConfirmKill(_)));
    let out = draw(&mut app);
    assert!(
        out.contains("kept   any uncommitted files (count unknown), saved locally"),
        "a git that does not answer reads unknown, never nothing:\n{out}"
    );
}

/// #1471: teardown deletes git-ignored files too (a local secrets file,
/// an ignored folder). They get their own row, a folder counted once, so
/// build output never reads as lost work; the untracked files are still
/// counted one per file.
#[tokio::test]
async fn kill_count_includes_ignored_files() {
    let repo = repo();
    let (mut app, _id, worktree) = running_in(repo.path(), 1472);
    std::fs::write(worktree.join(".gitignore"), "secrets.local\ncache/\n").unwrap();
    assert!(git(&worktree, &["add", ".gitignore"]));
    assert!(git(&worktree, &["commit", "-q", "-m", "ignore"]));
    std::fs::write(worktree.join("secrets.local"), "token").unwrap();
    std::fs::create_dir_all(worktree.join("cache/deep")).unwrap();
    std::fs::write(worktree.join("cache/a"), "a").unwrap();
    std::fs::write(worktree.join("cache/deep/b"), "b").unwrap();
    std::fs::create_dir(worktree.join("notes")).unwrap();
    std::fs::write(worktree.join("notes/n.txt"), "n").unwrap();
    std::fs::write(worktree.join("work.txt"), "w").unwrap();

    press(&mut app, KeyCode::Char('X')).await;
    assert!(matches!(app.tui_mode, TuiMode::ConfirmKill(_)));
    let out = draw(&mut app);
    assert!(
        out.contains("kept   2 uncommitted files, saved locally, not pushed"),
        "untracked files count one per file, ignored ones not among them:\n{out}"
    );
    assert!(
        out.contains("also   2 ignored files or folders, deleted"),
        "the ignored file and the ignored folder are listed apart:\n{out}"
    );
}

/// #1507: a record `maestro resume` kept can still say Running, but no
/// process runs it, so Kill has nothing to stop. `X` says so in a toast
/// instead of opening a dialog whose Enter silently does nothing.
#[tokio::test]
async fn kill_on_kept_record_explains_instead_of_silent_noop() {
    let mut app = crate::tui::make_test_app("maestro-kept-kill-1507");
    app.tui_mode = TuiMode::Dashboard;
    let mut kept = Session::new(
        "probe".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(1507),
        None,
    );
    kept.status = SessionStatus::Running;
    let id = kept.id;
    app.pool.keep_saved([&kept]);
    app.mark_session_at(0);

    press(&mut app, KeyCode::Char('X')).await;
    assert!(
        !matches!(app.tui_mode, TuiMode::ConfirmKill(_)),
        "no kill dialog for a record no process runs"
    );
    let out = draw(&mut app);
    assert!(out.contains("not running"), "X says why:\n{out}");
    let status = app.pool.get_session(id).map(|s| s.status);
    assert_eq!(
        status,
        Some(SessionStatus::Running),
        "the record is untouched"
    );
}

/// #1514: `pool.kill_session` acted on active sessions only, so Kill on a
/// queued session opened a dialog whose `⏎` did nothing. Now the dialog
/// says it removes the session from the queue, and `⏎` does that.
#[tokio::test]
async fn kill_on_queued_session_never_opens_a_do_nothing_dialog() {
    let mut app = crate::tui::make_test_app("maestro-queued-kill-1514");
    app.tui_mode = TuiMode::Dashboard;
    let queued = Session::new(
        "probe".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(1514),
        None,
    );
    let id = queued.id;
    app.pool.enqueue(queued);
    app.mark_session_at(0);

    press(&mut app, KeyCode::Char('X')).await;
    assert_eq!(app.tui_mode, TuiMode::ConfirmKill(id));
    let out = draw(&mut app);
    assert!(
        out.contains("from the queue?"),
        "the dialog says remove:\n{out}"
    );
    assert!(
        out.contains("gone   its place in the queue: it never starts"),
        "the dialog says what goes:\n{out}"
    );
    assert!(
        !out.contains("Stops the agent") && !out.contains("lost "),
        "nothing runs, so nothing stops and nothing is lost:\n{out}"
    );

    for c in "1514".chars() {
        press(&mut app, KeyCode::Char(c)).await;
    }
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.pool.queued_count(), 0, "it left the queue");
    let status = app.pool.get_session(id).map(|s| s.status);
    assert_eq!(
        status,
        Some(SessionStatus::Killed),
        "kept as a killed record"
    );
    assert!(!matches!(app.tui_mode, TuiMode::ConfirmKill(_)));
    assert!(app.pool.try_promote().is_empty(), "it never starts");
}
