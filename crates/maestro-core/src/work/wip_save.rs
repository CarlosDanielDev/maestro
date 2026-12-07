//! Never lose the work only a worktree holds (#1746). Before a worktree
//! is removed, and when a session ends, uncommitted files become a local
//! WIP commit ([`crate::git::GitOps::backup_wip`], whose canonical subject
//! the completion pipeline amends away). Nothing is pushed: WIP saves are
//! local only and pushing is the user's call (council 2026-12-07). The
//! branch holding that commit is kept. When the commit fails the worktree
//! must stay, and the user is told why.

use std::path::Path;
use std::process::Command;

use crate::git::{CliGitOps, GitOps};

use super::worktree_teardown::TeardownError;

/// What [`save_uncommitted`] did with a worktree's uncommitted files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WipSave {
    /// Nothing uncommitted (or no worktree): no commit was made.
    Clean,
    /// `files` uncommitted files were committed locally as WIP (not pushed).
    Saved { files: usize },
}

impl WipSave {
    /// The line the user sees, or `None` when nothing was saved.
    pub fn describe(self, branch: &str) -> Option<String> {
        match self {
            Self::Clean => None,
            Self::Saved { files } => {
                let s = if files == 1 { "" } else { "s" };
                Some(format!(
                    "saved {files} uncommitted file{s} locally on {branch}, not pushed \
                     — run `git push -u origin {branch}` to share"
                ))
            }
        }
    }
}

/// One line for the app's activity log about a session end's save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WipNotice {
    pub issue: Option<u64>,
    pub text: String,
    /// True when the work could not be saved and the worktree was kept.
    pub kept: bool,
}

/// The line the user sees when work could not be saved and the worktree
/// stays on disk. Only the first line of a git error is shown.
pub fn kept_message(path: &Path, reason: &str) -> String {
    let reason = first_line(reason);
    format!(
        "kept worktree {}: could not save ({reason})",
        path.display()
    )
}

/// Commit every uncommitted file in `worktree` as a local WIP commit.
/// Never pushes. `Err` carries the reason: the caller must then keep the
/// worktree.
pub fn save_uncommitted(issue_number: u64, worktree: &Path) -> Result<WipSave, String> {
    let files = uncommitted_count(worktree)?;
    if files == 0 {
        return Ok(WipSave::Clean);
    }
    // A local WIP commit at HEAD is amended, never stacked: the pipeline
    // amends only the top one away.
    if CliGitOps.head_is_wip_backup(worktree).unwrap_or(false) && head_is_local_only(worktree) {
        git_ok(worktree, &["add", "-A"])?;
        git_ok(worktree, &["commit", "-q", "--amend", "--no-edit"])?;
    } else {
        (CliGitOps.backup_wip(worktree, issue_number)).map_err(|e| e.to_string())?;
    }
    Ok(WipSave::Saved { files })
}

/// True when no remote-tracking ref holds HEAD, so amending it rewrites
/// nothing anyone else has. Unknown counts as shared.
fn head_is_local_only(worktree: &Path) -> bool {
    let out = Command::new("git")
        .args([
            "for-each-ref",
            "--contains",
            "HEAD",
            "--format=%(refname)",
            "refs/remotes",
        ])
        .current_dir(worktree)
        .output();
    out.is_ok_and(|o| o.status.success() && o.stdout.is_empty())
}

/// Run `git <args>` in `dir`; `Err` carries git's first stderr line.
fn git_ok(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git {} failed: {e}", args[0]))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(format!("git {} failed: {}", args[0], first_line(&stderr)))
}

/// Teardown's guard: commit what only `path` holds, or refuse
/// ([`TeardownError::Unsaved`]) so the worktree stays.
pub(super) fn save_before_remove(issue_number: u64, path: &Path) -> Result<WipSave, TeardownError> {
    save_uncommitted(issue_number, path).map_err(|reason| {
        tracing::warn!(path = %path.display(), "{reason}");
        TeardownError::Unsaved {
            path: path.to_path_buf(),
            reason: first_line(&reason),
        }
    })
}

/// How many files `git status` lists as uncommitted (untracked ones one by
/// one). Ignored files are not work and are not counted.
fn uncommitted_count(worktree: &Path) -> Result<usize, String> {
    let output = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=all"])
        .current_dir(worktree)
        .output()
        .map_err(|e| format!("git status failed: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git status failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).lines().count())
}

/// The first non-empty line of a (possibly multi-line) git error.
fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or("unknown error").to_string()
}

#[cfg(test)]
#[path = "wip_save_tests.rs"]
mod tests;
