//! Never lose the work only a worktree holds (#1746). Before a worktree
//! is removed, and when a session ends, uncommitted files become a WIP
//! commit with the canonical backup subject ([`crate::git::GitOps::backup_wip`]
//! uses the same one, so the completion pipeline amends it away) and the
//! branch is pushed. When that fails the worktree must stay, and the user
//! is told why.

use std::path::Path;
use std::process::Command;

use crate::git::{CliGitOps, GitOps, WIP_SUBJECT_PREFIX, WIP_SUBJECT_SUFFIX};

use super::unique_commits::unique_commit_count;
use super::worktree_teardown::{TeardownError, is_branch_missing};

/// What [`save_uncommitted`] did with a worktree's uncommitted files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WipSave {
    /// Nothing uncommitted (or no worktree): no commit was made.
    Clean,
    /// `files` uncommitted files were committed as WIP and pushed.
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
                    "saved {files} uncommitted file{s} to {branch} as WIP"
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

/// Commit every uncommitted file in `worktree` as WIP and push `branch`.
/// `Err` carries the reason: the caller must then keep the worktree.
pub fn save_uncommitted(
    issue_number: u64,
    worktree: &Path,
    branch: &str,
) -> Result<WipSave, String> {
    let files = uncommitted_count(worktree)?;
    if files == 0 {
        return Ok(WipSave::Clean);
    }
    push_wip(issue_number, worktree, branch)?;
    Ok(WipSave::Saved { files })
}

/// Teardown's guard: save what only `path` holds, or refuse. When the
/// branch is about to be deleted (`deletes_branch`), commits only it
/// holds are pushed first too.
pub(super) fn save_before_remove(
    issue_number: u64,
    path: &Path,
    branch: &str,
    deletes_branch: bool,
) -> Result<WipSave, TeardownError> {
    let unsaved = |reason: String| {
        tracing::warn!(path = %path.display(), "{reason}");
        TeardownError::Unsaved {
            path: path.to_path_buf(),
            reason: first_line(&reason),
        }
    };
    let saved = save_uncommitted(issue_number, path, branch).map_err(unsaved)?;
    if saved == WipSave::Clean && deletes_branch && holds_unpushed(path, branch) {
        push_wip(issue_number, path, branch).map_err(unsaved)?;
    }
    Ok(saved)
}

/// Whether `branch` may hold commits no other ref has: an uncountable
/// branch does too, unless git says it does not exist.
fn holds_unpushed(path: &Path, branch: &str) -> bool {
    match unique_commit_count(path, branch) {
        Some(n) => n > 0,
        None => !is_branch_missing(path, branch),
    }
}

/// Commit anything uncommitted under the canonical WIP subject, then push
/// `branch` to `origin`.
fn push_wip(issue_number: u64, worktree: &Path, branch: &str) -> Result<(), String> {
    let subject = format!("{WIP_SUBJECT_PREFIX}{issue_number}{WIP_SUBJECT_SUFFIX}");
    (CliGitOps.commit_and_push(worktree, branch, &subject)).map_err(|e| e.to_string())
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
