//! #1844: "does this branch hold anything GitHub would put in a PR?"
//! GitHub compares the head with the remote base, so the count is taken
//! against `origin/<base>` first; the local `<base>` ref is only the
//! fallback when the remote ref is missing (no remote, never fetched).
//! A stale local base used to read "ahead" while the pushed branch was
//! already contained in `origin/<base>` ("No commits between").

use anyhow::Result;
use std::path::Path;
use std::process::Command;

/// Commits in `head` that are not in the base, `origin/<base>` first.
pub(crate) fn commits_ahead(worktree_path: &Path, head: &str, base: &str) -> Result<u64> {
    // Defense in depth (#514 security review INFO-2): refuse refs that
    // start with `-` so a regressed upstream branch validator can't
    // turn the rev-list range into a flag-injection vector.
    if head.starts_with('-') || base.starts_with('-') {
        anyhow::bail!("invalid ref: branch and base must not start with `-`");
    }
    rev_list_count(worktree_path, &format!("origin/{base}..{head}"))
        .or_else(|_| rev_list_count(worktree_path, &format!("{base}..{head}")))
}

/// True when the worktree has uncommitted changes or `HEAD` has commits
/// beyond the base: there is something to push and open a PR for.
pub(crate) fn has_changes_to_publish(worktree_path: &Path, base: &str) -> Result<bool> {
    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(worktree_path)
        .output()?;
    if !status.status.success() {
        anyhow::bail!(
            "git status failed: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        );
    }
    if !String::from_utf8_lossy(&status.stdout).trim().is_empty() {
        return Ok(true);
    }
    Ok(commits_ahead(worktree_path, "HEAD", base)? > 0)
}

fn rev_list_count(worktree_path: &Path, range: &str) -> Result<u64> {
    let output = Command::new("git")
        .args(["rev-list", "--count", range])
        .current_dir(worktree_path)
        .output()?;
    if !output.status.success() {
        anyhow::bail!(
            "git rev-list failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .trim()
        .parse()
        .map_err(|e| anyhow::anyhow!("parsing rev-list count `{}`: {}", stdout.trim(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    /// A clone of a bare origin with one commit on `main`; the clone's
    /// local `main` is then left behind a newer `origin/main`.
    fn fixture() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let origin = tmp.path().join("origin.git");
        let seed = tmp.path().join("seed");
        let wt = tmp.path().join("wt");
        std::fs::create_dir_all(&seed).unwrap();
        git(
            tmp.path(),
            &["init", "-q", "--bare", "-b", "main", "origin.git"],
        );
        git(&seed, &["init", "-q", "-b", "main"]);
        for args in [
            &["config", "user.email", "t@t"][..],
            &["config", "user.name", "t"],
            &["commit", "-q", "--allow-empty", "-m", "one"],
            &["remote", "add", "origin", origin.to_str().unwrap()],
            &["push", "-q", "origin", "main"],
        ] {
            git(&seed, args);
        }
        git(tmp.path(), &["clone", "-q", origin.to_str().unwrap(), "wt"]);
        git(&seed, &["commit", "-q", "--allow-empty", "-m", "two"]);
        git(&seed, &["push", "-q", "origin", "main"]);
        // The worktree branch is the newer origin/main; local main is stale.
        git(&wt, &["fetch", "-q", "origin"]);
        git(
            &wt,
            &["checkout", "-q", "-b", "maestro/issue-1", "origin/main"],
        );
        (tmp, wt)
    }

    #[test]
    fn branch_equal_to_origin_base_has_nothing_to_publish() {
        let (_tmp, wt) = fixture();
        // The stale local `main` would say 1 ahead; origin says 0.
        assert_eq!(
            rev_list_count(&wt, "main..maestro/issue-1").unwrap(),
            1,
            "fixture: local main is stale"
        );
        assert_eq!(commits_ahead(&wt, "maestro/issue-1", "main").unwrap(), 0);
        assert!(!has_changes_to_publish(&wt, "main").unwrap());
    }

    #[test]
    fn a_commit_or_a_dirty_file_is_something_to_publish() {
        let (_tmp, wt) = fixture();
        std::fs::write(wt.join("new.txt"), "x").unwrap();
        assert!(has_changes_to_publish(&wt, "main").unwrap(), "dirty tree");
        git(&wt, &["add", "."]);
        git(
            &wt,
            &[
                "-c",
                "user.email=t@t",
                "-c",
                "user.name=t",
                "commit",
                "-q",
                "-m",
                "c",
            ],
        );
        assert!(has_changes_to_publish(&wt, "main").unwrap(), "one commit");
        assert_eq!(commits_ahead(&wt, "HEAD", "main").unwrap(), 1);
    }

    #[test]
    fn missing_origin_ref_falls_back_to_local_base() {
        let (_tmp, wt) = fixture();
        assert_eq!(commits_ahead(&wt, "maestro/issue-1", "nope").ok(), None);
        git(&wt, &["remote", "remove", "origin"]);
        assert_eq!(commits_ahead(&wt, "maestro/issue-1", "main").unwrap(), 1);
    }

    #[test]
    fn dash_refs_are_refused() {
        let (_tmp, wt) = fixture();
        assert!(commits_ahead(&wt, "-x", "main").is_err());
        assert!(commits_ahead(&wt, "HEAD", "--all").is_err());
    }
}
