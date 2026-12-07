//! #1746: teardown never destroys work that exists nowhere else, and never
//! pushes it. Real git in temp dirs; `origin` is a local bare repo, so the
//! tests can prove nothing reached it.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::work::unique_commits::wipe_worktree_keeping_unpushed;
use crate::work::worktree_teardown::wipe_worktree;

const BRANCH: &str = "maestro/issue-1746";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git must be on PATH");
    assert!(out.status.success(), "git {args:?} failed in {dir:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repo with `tracked.txt` committed on `main`, a worktree on `BRANCH`
/// under `.maestro/worktrees`, and — `with_origin` — a bare `origin`.
struct Fixture {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    origin: PathBuf,
    root: PathBuf,
    worktree: PathBuf,
}

fn fixture(with_origin: bool) -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    let origin = tmp.path().join("origin.git");
    std::fs::create_dir_all(&repo).expect("mkdir");
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.email", "ci@example.com"],
        &["config", "user.name", "CI"],
        &["config", "commit.gpgsign", "false"],
    ] {
        git(&repo, args);
    }
    std::fs::write(repo.join("tracked.txt"), "v1\n").expect("write");
    git(&repo, &["add", "tracked.txt"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    if with_origin {
        git(tmp.path(), &["init", "-q", "--bare", "origin.git"]);
        let url = origin.to_string_lossy().to_string();
        git(&repo, &["remote", "add", "origin", &url]);
        git(&repo, &["push", "-q", "origin", "main"]);
    }
    let root = repo.join(".maestro").join("worktrees");
    std::fs::create_dir_all(&root).expect("mkdir root");
    let worktree = root.join("issue-1746");
    let wt = worktree.to_string_lossy().to_string();
    git(&repo, &["worktree", "add", "-q", "-b", BRANCH, &wt]);
    Fixture {
        _tmp: tmp,
        repo,
        origin,
        root,
        worktree,
    }
}

/// Edit a tracked file and add an untracked one: two uncommitted files.
fn make_dirty(worktree: &Path) {
    std::fs::write(worktree.join("tracked.txt"), "v2\n").expect("write");
    std::fs::write(worktree.join("new.txt"), "agent work\n").expect("write");
}

/// Whether `rev` resolves in `dir` (`git rev-parse --verify -q`).
fn resolves(dir: &Path, rev: &str) -> bool {
    Command::new("git")
        .args(["rev-parse", "--verify", "-q", rev])
        .current_dir(dir)
        .output()
        .expect("git must be on PATH")
        .status
        .success()
}

/// A pre-commit hook (shared by every worktree) that refuses all commits.
/// `core.hooksPath` is set in the repo so a global hooks path cannot win.
fn refuse_commits(repo: &Path) {
    let hooks = repo.join(".git").join("refuse-hooks");
    std::fs::create_dir_all(&hooks).expect("mkdir");
    git(
        repo,
        &["config", "core.hooksPath", &hooks.to_string_lossy()],
    );
    let hook = hooks.join("pre-commit");
    std::fs::write(&hook, "#!/bin/sh\necho refused >&2\nexit 1\n").expect("write hook");
    let ok = Command::new("chmod")
        .arg("+x")
        .arg(&hook)
        .status()
        .expect("chmod");
    assert!(ok.success());
}

#[test]
fn wipe_commits_uncommitted_files_locally_and_keeps_the_branch() {
    let f = fixture(true);
    make_dirty(&f.worktree);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Saved { files: 2 });
    assert!(
        !f.worktree.exists(),
        "the worktree folder goes once committed"
    );
    assert_eq!(
        git(&f.repo, &["show", &format!("{BRANCH}:tracked.txt")]),
        "v2"
    );
    assert_eq!(
        git(&f.repo, &["show", &format!("{BRANCH}:new.txt")]),
        "agent work"
    );
    let subject = git(&f.repo, &["log", "-1", "--format=%s", BRANCH]);
    assert!(
        subject.starts_with(crate::git::WIP_SUBJECT_PREFIX),
        "canonical WIP subject, got {subject:?}"
    );
    assert!(!resolves(&f.origin, BRANCH), "nothing is pushed");
}

#[test]
fn wipe_never_deletes_a_branch_holding_local_only_commits() {
    let f = fixture(true);
    git(
        &f.worktree,
        &["commit", "-q", "--allow-empty", "-m", "agent"],
    );
    let head = git(&f.worktree, &["rev-parse", "HEAD"]);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Clean, "nothing was uncommitted");
    assert!(!f.worktree.exists(), "the worktree folder goes");
    assert_eq!(git(&f.repo, &["rev-parse", BRANCH]), head, "branch kept");
    assert!(!resolves(&f.origin, BRANCH), "nothing is pushed");
}

#[test]
fn wipe_keeps_a_dirty_worktree_when_the_commit_fails() {
    let f = fixture(false);
    refuse_commits(&f.repo);
    make_dirty(&f.worktree);

    let err = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect_err("must refuse");

    assert!(matches!(err, TeardownError::Unsaved { .. }), "got {err:?}");
    let text = err.to_string();
    let canon = f.worktree.canonicalize().expect("canonical");
    assert!(
        text.starts_with(&format!("kept worktree {}", canon.display()))
            && text.contains("could not save ("),
        "the user is told, got {text:?}"
    );
    let new = std::fs::read_to_string(f.worktree.join("new.txt")).expect("still there");
    assert_eq!(new, "agent work\n");
    assert!(resolves(&f.repo, BRANCH), "the branch stays");
}

#[test]
fn keeping_teardown_commits_uncommitted_files_locally_too() {
    let f = fixture(true);
    make_dirty(&f.worktree);

    let saved =
        wipe_worktree_keeping_unpushed(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Saved { files: 2 });
    assert!(!f.worktree.exists());
    assert_eq!(
        git(&f.repo, &["show", &format!("{BRANCH}:new.txt")]),
        "agent work"
    );
    assert!(!resolves(&f.origin, BRANCH), "nothing is pushed");
}

#[test]
fn clean_worktree_and_branch_are_removed() {
    let f = fixture(false);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Clean);
    assert!(!f.worktree.exists());
    assert!(
        !resolves(&f.repo, BRANCH),
        "a branch with nothing of its own goes"
    );
}

#[test]
fn describe_and_kept_message_wording() {
    assert_eq!(WipSave::Clean.describe("b"), None);
    assert_eq!(
        WipSave::Saved { files: 1 }.describe("maestro/x").as_deref(),
        Some(
            "saved 1 uncommitted file locally on maestro/x, not pushed \
             — run `git push -u origin maestro/x` to share"
        )
    );
    let three = WipSave::Saved { files: 3 }
        .describe("maestro/x")
        .expect("saved");
    assert!(three.starts_with("saved 3 uncommitted files locally on maestro/x"));
    assert_eq!(
        kept_message(Path::new("/w/x"), "commit refused"),
        "kept worktree /w/x: could not save (commit refused)"
    );
}

/// The save never talks to a remote: with `origin` pointing at a path that
/// does not exist, any push or fetch would fail, yet teardown succeeds. So
/// no credential prompt or network wait can block it.
#[test]
fn save_never_contacts_the_remote() {
    let f = fixture(false);
    let gone = f
        .repo
        .join("no-such-origin.git")
        .to_string_lossy()
        .to_string();
    git(&f.repo, &["remote", "add", "origin", &gone]);
    make_dirty(&f.worktree);
    git(
        &f.worktree,
        &["commit", "-q", "--allow-empty", "-m", "agent"],
    );

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("no remote needed");

    assert_eq!(saved, WipSave::Saved { files: 2 });
    assert!(!f.worktree.exists());
    assert!(
        resolves(&f.repo, BRANCH),
        "the branch with the WIP commit stays"
    );
}

/// Commits `BRANCH` has that `main` lacks.
fn ahead_of_main(repo: &Path) -> String {
    git(repo, &["rev-list", "--count", &format!("main..{BRANCH}")])
}

/// A second save on a branch whose HEAD is already the local WIP commit
/// amends it: one WIP commit, never a stack the pipeline cannot amend away.
#[test]
fn a_second_save_amends_the_wip_commit_instead_of_stacking() {
    let f = fixture(false);
    std::fs::write(f.worktree.join("first.txt"), "one\n").expect("write");
    assert_eq!(
        save_uncommitted(1746, &f.worktree),
        Ok(WipSave::Saved { files: 1 })
    );
    std::fs::write(f.worktree.join("second.txt"), "two\n").expect("write");

    assert_eq!(
        save_uncommitted(1746, &f.worktree),
        Ok(WipSave::Saved { files: 1 })
    );

    assert_eq!(ahead_of_main(&f.repo), "1", "still one WIP commit");
    assert_eq!(
        git(&f.repo, &["show", &format!("{BRANCH}:first.txt")]),
        "one"
    );
    assert_eq!(
        git(&f.repo, &["show", &format!("{BRANCH}:second.txt")]),
        "two"
    );
}

/// A WIP commit that is already on a remote is never rewritten: the next
/// save adds a new commit on top.
#[test]
fn a_pushed_wip_commit_is_not_amended() {
    let f = fixture(true);
    std::fs::write(f.worktree.join("first.txt"), "one\n").expect("write");
    assert_eq!(
        save_uncommitted(1746, &f.worktree),
        Ok(WipSave::Saved { files: 1 })
    );
    git(&f.worktree, &["push", "-q", "origin", BRANCH]);
    std::fs::write(f.worktree.join("second.txt"), "two\n").expect("write");

    assert_eq!(
        save_uncommitted(1746, &f.worktree),
        Ok(WipSave::Saved { files: 1 })
    );

    assert_eq!(
        ahead_of_main(&f.repo),
        "2",
        "the pushed commit stays as it was"
    );
}
