//! A session worktree starts from `origin/<base>`, never from whatever the
//! user has checked out. Trial run 03: local `main` was 2 commits ahead of
//! GitHub, so the session PR carried 15 files for a 1-file task.

use std::path::Path;
use std::process::Command;

use super::{GitWorktreeManager, WorktreeManager};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, msg: &str) -> String {
    git(dir, &["commit", "-q", "--allow-empty", "-m", msg]);
    git(dir, &["rev-parse", "HEAD"])
}

/// Repo whose `main` has one pushed commit, then one unpushed commit, and
/// whose HEAD is a feature branch. Returns (tmp, pushed main sha).
fn dirty_local_repo(with_origin: bool) -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let repo = tmp.path().join("repo");
    std::fs::create_dir_all(&repo).expect("mkdir");
    git(&repo, &["init", "-q", "-b", "main"]);
    let pushed = commit(&repo, "pushed");
    if with_origin {
        let origin = tmp.path().join("origin.git");
        git(
            tmp.path(),
            &[
                "init",
                "-q",
                "--bare",
                "-b",
                "main",
                origin.to_str().expect("utf8"),
            ],
        );
        git(
            &repo,
            &["remote", "add", "origin", origin.to_str().expect("utf8")],
        );
        git(&repo, &["push", "-q", "origin", "main"]);
    }
    commit(&repo, "unpushed local main");
    git(&repo, &["checkout", "-q", "-b", "feature"]);
    commit(&repo, "feature work");
    (tmp, pushed)
}

fn worktree_head(manager: &GitWorktreeManager, slug: &str) -> String {
    let path = manager.create(slug).expect("create worktree");
    git(&path, &["rev-parse", "HEAD"])
}

#[test]
fn worktree_starts_from_origin_base_not_local_head() {
    let (tmp, pushed) = dirty_local_repo(true);
    let manager = GitWorktreeManager::new(tmp.path().join("repo")).with_base_branch("main");

    assert_eq!(worktree_head(&manager, "issue-1"), pushed);
}

#[test]
fn worktree_fetches_origin_so_a_stale_tracking_ref_is_not_used() {
    let (tmp, _) = dirty_local_repo(true);
    // Someone else pushes to origin/main; the local tracking ref is now stale.
    let other = tmp.path().join("other");
    git(
        tmp.path(),
        &[
            "clone",
            "-q",
            tmp.path().join("origin.git").to_str().expect("utf8"),
            "other",
        ],
    );
    let newer = commit(&other, "pushed by someone else");
    git(&other, &["push", "-q", "origin", "main"]);

    let manager = GitWorktreeManager::new(tmp.path().join("repo")).with_base_branch("main");

    assert_eq!(worktree_head(&manager, "issue-2"), newer);
}

#[test]
fn worktree_without_remote_falls_back_to_local_base_not_head() {
    let (tmp, _) = dirty_local_repo(false);
    let repo = tmp.path().join("repo");
    let local_main = git(&repo, &["rev-parse", "main"]);
    let manager = GitWorktreeManager::new(repo).with_base_branch("main");

    assert_eq!(worktree_head(&manager, "issue-3"), local_main);
}

/// `base_branch` comes from the repo's maestro.toml (untrusted until the
/// trust gate). A refspec there must not let `git fetch` write local refs.
#[test]
fn base_branch_refspec_is_rejected_and_no_local_ref_is_written() {
    let (tmp, _) = dirty_local_repo(true);
    let repo = tmp.path().join("repo");
    let feature_before = git(&repo, &["rev-parse", "feature"]);

    for evil in [
        "+main:refs/heads/feature",
        "main:refs/heads/victim",
        "main~1",
        "a..b",
        "ma in",
    ] {
        let manager = GitWorktreeManager::new(repo.clone()).with_base_branch(evil);
        assert!(
            manager.create("issue-9").is_err(),
            "{evil:?} must be rejected"
        );
    }

    assert_eq!(git(&repo, &["rev-parse", "feature"]), feature_before);
    assert!(git(&repo, &["branch", "--list", "victim"]).is_empty());
}
