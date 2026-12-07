//! #1746: teardown never destroys work that exists nowhere else. Real git
//! in temp dirs; `origin` is a local bare repo, so a push needs no network.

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

/// The content of `file` on `BRANCH` in the bare origin.
fn on_origin(origin: &Path, file: &str) -> String {
    git(origin, &["show", &format!("{BRANCH}:{file}")])
}

#[test]
fn wipe_saves_uncommitted_files_to_origin_before_removing() {
    let f = fixture(true);
    make_dirty(&f.worktree);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Saved { files: 2 });
    assert!(!f.worktree.exists(), "the worktree is removed once saved");
    assert_eq!(on_origin(&f.origin, "tracked.txt"), "v2", "edit kept");
    assert_eq!(
        on_origin(&f.origin, "new.txt"),
        "agent work",
        "new file kept"
    );
    let subject = git(&f.origin, &["log", "-1", "--format=%s", BRANCH]);
    assert!(
        subject.starts_with(crate::git::WIP_SUBJECT_PREFIX),
        "canonical WIP subject, got {subject:?}"
    );
}

#[test]
fn wipe_pushes_unpushed_commits_before_deleting_the_branch() {
    let f = fixture(true);
    git(
        &f.worktree,
        &["commit", "-q", "--allow-empty", "-m", "agent"],
    );
    let head = git(&f.worktree, &["rev-parse", "HEAD"]);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Clean, "nothing was uncommitted");
    assert!(!f.worktree.exists(), "the worktree is removed once pushed");
    assert_eq!(
        git(&f.origin, &["rev-parse", BRANCH]),
        head,
        "commit pushed"
    );
}

#[test]
fn wipe_keeps_a_dirty_worktree_when_the_push_fails() {
    let f = fixture(false);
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
    assert!(f.worktree.exists(), "the worktree stays");
    let new = std::fs::read_to_string(f.worktree.join("new.txt")).expect("still there");
    assert_eq!(new, "agent work\n");
    let kept = git(&f.repo, &["rev-parse", "--verify", "-q", BRANCH]);
    assert!(!kept.is_empty(), "the branch stays");
}

#[test]
fn wipe_keeps_unpushed_commits_when_the_push_fails() {
    let f = fixture(false);
    git(
        &f.worktree,
        &["commit", "-q", "--allow-empty", "-m", "agent"],
    );
    let head = git(&f.worktree, &["rev-parse", "HEAD"]);

    let err = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect_err("must refuse");

    assert!(matches!(err, TeardownError::Unsaved { .. }), "got {err:?}");
    assert!(f.worktree.exists(), "the worktree stays");
    assert_eq!(git(&f.repo, &["rev-parse", BRANCH]), head, "commit kept");
}

#[test]
fn keeping_teardown_saves_uncommitted_files_too() {
    let f = fixture(true);
    make_dirty(&f.worktree);

    let saved =
        wipe_worktree_keeping_unpushed(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Saved { files: 2 });
    assert!(!f.worktree.exists());
    assert_eq!(on_origin(&f.origin, "new.txt"), "agent work");
}

#[test]
fn clean_worktree_is_removed_without_a_remote() {
    let f = fixture(false);

    let saved = wipe_worktree(1746, &f.worktree, BRANCH, &f.root).expect("teardown");

    assert_eq!(saved, WipSave::Clean);
    assert!(!f.worktree.exists());
}

#[test]
fn describe_and_kept_message_wording() {
    assert_eq!(WipSave::Clean.describe("b"), None);
    assert_eq!(
        WipSave::Saved { files: 1 }.describe("maestro/x").as_deref(),
        Some("saved 1 uncommitted file to maestro/x as WIP")
    );
    assert_eq!(
        WipSave::Saved { files: 3 }.describe("maestro/x").as_deref(),
        Some("saved 3 uncommitted files to maestro/x as WIP")
    );
    assert_eq!(
        kept_message(Path::new("/w/x"), "push failed"),
        "kept worktree /w/x: could not save (push failed)"
    );
}
