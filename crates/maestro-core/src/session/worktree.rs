use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::git::{CliGitOps, GitOps};
use crate::util::validate_slug;
use crate::work::unique_commits::wipe_worktree_keeping_unpushed;
use crate::work::wip_save::{WipSave, save_uncommitted};
use crate::work::worktree_teardown::TeardownError;

/// Trait for managing git worktrees. Mockable in tests.
pub trait WorktreeManager: Send {
    /// Create a worktree at `.maestro/worktrees/<slug>` on branch `maestro/<slug>`.
    /// Returns the absolute path to the worktree directory.
    fn create(&self, slug: &str) -> Result<PathBuf>;

    /// Remove the worktree for the given slug.
    fn remove(&self, slug: &str) -> Result<()>;

    /// Check if a worktree exists for the given slug.
    #[allow(dead_code)] // Reason: worktree existence check — used in session orchestration
    fn exists(&self, slug: &str) -> bool;

    /// #1746: commit the slug's uncommitted files as a local WIP commit
    /// ([`save_uncommitted`]; never pushed). `Err` carries the reason; the caller
    /// must then keep the worktree. Test doubles without a real worktree
    /// have nothing to save, hence the default.
    fn save_wip(&self, _slug: &str, _issue_number: u64) -> Result<WipSave, String> {
        Ok(WipSave::Clean)
    }

    /// #1746: whether the slug's worktree HEAD is a WIP backup commit an
    /// earlier session left. Test doubles have none, hence the default.
    fn has_wip_head(&self, _slug: &str) -> bool {
        false
    }
}

/// Real implementation using `git worktree` commands.
pub struct GitWorktreeManager {
    repo_root: PathBuf,
    base_branch: Option<String>,
}

impl GitWorktreeManager {
    pub fn new(repo_root: PathBuf) -> Self {
        Self {
            repo_root,
            base_branch: None,
        }
    }

    /// Start new worktrees from `origin/<base>` (fetched first), falling back
    /// to local `<base>` when there is no reachable remote. Without it,
    /// worktrees start from the checkout's current HEAD.
    pub fn with_base_branch(mut self, base_branch: impl Into<String>) -> Self {
        self.base_branch = Some(base_branch.into());
        self
    }

    fn worktree_dir(&self) -> PathBuf {
        self.repo_root.join(".maestro").join("worktrees")
    }

    fn worktree_path(&self, slug: &str) -> PathBuf {
        self.worktree_dir().join(slug)
    }

    fn branch_name(&self, slug: &str) -> String {
        format!("maestro/{}", slug)
    }

    /// Where a new session branch starts: fresh `origin/<base>`, else local
    /// `<base>` (offline or no remote). Never the checkout's HEAD, which may
    /// hold unpushed commits or another feature branch.
    // ponytail: fetch is blocking with no timeout; GIT_TERMINAL_PROMPT=0 stops
    // credential prompts, a hung ssh would still stall session start.
    fn start_point(&self) -> Result<Option<String>> {
        let Some(base) = self.base_branch.as_deref() else {
            return Ok(None);
        };
        crate::util::validate_gh_arg(base, "base branch")?;
        let git_ok = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .env("GIT_TERMINAL_PROMPT", "0")
                .current_dir(&self.repo_root)
                .output()
                .is_ok_and(|o| o.status.success())
        };
        // base comes from repo config: only a plain branch name, and a fixed
        // fetch destination, so it can never write a local ref.
        let plain = !base.contains(['^', '~', ':', '+', '*', '?', '[', '\\'])
            && git_ok(&["check-ref-format", "--branch", base]);
        if !plain {
            anyhow::bail!("base branch {base:?} is not a plain branch name");
        }
        // Not a repo: let `git worktree add` fail with git's own error, which
        // `explain_add_failure` turns into the #1848 hint.
        if !git_ok(&["rev-parse", "--git-dir"]) {
            return Ok(None);
        }
        let refspec = format!("refs/heads/{base}:refs/remotes/origin/{base}");
        if !git_ok(&["fetch", "-q", "origin", "--", &refspec]) {
            tracing::warn!(base, "git fetch origin failed; using local base branch");
        }
        let remote = format!("origin/{base}");
        for candidate in [remote.as_str(), base] {
            if git_ok(&[
                "rev-parse",
                "--verify",
                "-q",
                &format!("{candidate}^{{commit}}"),
            ]) {
                return Ok(Some(candidate.to_string()));
            }
        }
        anyhow::bail!("base branch `{base}` not found locally or on origin")
    }

    /// Guarded teardown step used by [`WorktreeManager::remove`] (#938). Routes
    /// the worktree + branch removal through the sanity-checked
    /// [`wipe_worktree_keeping_unpushed`] primitive: a branch with unpushed
    /// commits is kept (#1469). `issue_number` is unattributed here (the
    /// slug, not an issue id, owns these worktrees), so `0` is passed for the
    /// tracing field only. Returns the typed error so the caller can choose to
    /// warn-and-continue (best-effort cleanup).
    fn guarded_remove(
        path: &Path,
        branch: &str,
        worktree_root: &Path,
    ) -> Result<(), TeardownError> {
        wipe_worktree_keeping_unpushed(0, path, branch, worktree_root).map(drop)
    }

    /// `git worktree add` for `slug` on branch `maestro/<slug>`, reusing
    /// the branch when it already exists.
    fn add(&self, slug: &str) -> Result<PathBuf> {
        let path = self.worktree_path(slug);
        let branch = self.branch_name(slug);

        // Ensure parent dir exists
        std::fs::create_dir_all(self.worktree_dir())?;

        let mut add = std::process::Command::new("git");
        add.arg("worktree")
            .arg("add")
            .arg(&path)
            .arg("-b")
            .arg(&branch);
        if let Some(start) = self.start_point()? {
            add.arg(start);
        }
        let output = add.current_dir(&self.repo_root).output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // If branch already exists, try without -b
            if stderr.contains("already exists") {
                let output2 = std::process::Command::new("git")
                    .arg("worktree")
                    .arg("add")
                    .arg(&path)
                    .arg(&branch)
                    .current_dir(&self.repo_root)
                    .output()?;
                if !output2.status.success() {
                    anyhow::bail!(
                        "git worktree add failed: {}",
                        String::from_utf8_lossy(&output2.stderr)
                    );
                }
            } else {
                anyhow::bail!("git worktree add failed: {}", stderr);
            }
        }

        Ok(path)
    }
}

impl WorktreeManager for GitWorktreeManager {
    /// #1848: a failed add (a failing `post-checkout` hook, say) can leave
    /// a half-made worktree that would break every re-run. It is removed,
    /// but only when this call made it: a path that was there before is
    /// never touched.
    fn create(&self, slug: &str) -> Result<PathBuf> {
        validate_slug(slug)?;
        let path = self.worktree_path(slug);
        let existed = path.exists();
        let created = self.add(slug);
        if created.is_err() && !existed && self.exists(slug) {
            self.remove(slug)?;
        }
        created.map_err(|e| explain_add_failure(&e.to_string(), existed.then_some(&path)))
    }

    fn remove(&self, slug: &str) -> Result<()> {
        validate_slug(slug)?;
        let path = self.worktree_path(slug);
        let branch = self.branch_name(slug);
        // #938: route the destructive step through the hardened `wipe_worktree`
        // primitive so it inherits the root sanity-check (refuses `/` / `$HOME`,
        // canonicalized containment) and the leading-dash injection guard. Keep
        // the existing best-effort contract: a refusal or git failure is logged,
        // never propagated — `remove` has always returned `Ok` on failure.
        if let Err(e) = Self::guarded_remove(&path, &branch, &self.worktree_dir()) {
            tracing::warn!("worktree teardown refused/failed for {}: {}", slug, e);
        }
        Ok(())
    }

    fn exists(&self, slug: &str) -> bool {
        if validate_slug(slug).is_err() {
            return false;
        }
        self.worktree_path(slug).exists()
    }

    /// Only `.maestro/worktrees/<slug>` is touched — never the cwd a
    /// session falls back to when it has no worktree.
    fn save_wip(&self, slug: &str, issue_number: u64) -> Result<WipSave, String> {
        validate_slug(slug).map_err(|e| e.to_string())?;
        let path = self.worktree_path(slug);
        if !path.exists() {
            return Ok(WipSave::Clean);
        }
        save_uncommitted(issue_number, &path)
    }

    fn has_wip_head(&self, slug: &str) -> bool {
        let path = self.worktree_path(slug);
        validate_slug(slug).is_ok()
            && path.exists()
            && CliGitOps.head_is_wip_backup(&path).unwrap_or(false)
    }
}

/// #1848: the line the user sees when `git worktree add` failed: what to
/// do for the two cases we can name, else git's error on one line.
fn explain_add_failure(err: &str, kept: Option<&PathBuf>) -> anyhow::Error {
    if err.contains("not a git repository") {
        return anyhow::anyhow!(
            "maestro runs every agent in a git worktree — run this inside a git repository"
        );
    }
    if let Some(path) = kept {
        let path = path.display();
        return anyhow::anyhow!(
            "{path} already exists, maybe kept by an earlier session: save any work in it, \
             then remove it (`git worktree remove {path}`, or `maestro clean` if git does \
             not list it) and launch again"
        );
    }
    anyhow::anyhow!("{}", one_line(err))
}

/// #1848: a (multi-line) git error as one line for the logs, without
/// git's progress lines.
pub fn one_line(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|l| {
        !l.is_empty() && !l.starts_with("Preparing worktree") && !l.starts_with("HEAD is now at")
    });
    lines.collect::<Vec<_>>().join(" · ")
}

/// Mock worktree manager for testing.
#[allow(dead_code)] // Reason: test mock — used in integration tests
pub struct MockWorktreeManager {
    created: std::sync::Mutex<Vec<String>>,
    fail_create: std::sync::Mutex<bool>,
}

#[allow(dead_code)] // Reason: test mock API — used in integration tests
impl MockWorktreeManager {
    pub fn new() -> Self {
        Self {
            created: std::sync::Mutex::new(Vec::new()),
            fail_create: std::sync::Mutex::new(false),
        }
    }

    pub fn set_create_error(&self, fail: bool) {
        *self.fail_create.lock().unwrap() = fail;
    }

    pub fn created_slugs(&self) -> Vec<String> {
        self.created.lock().unwrap().clone()
    }
}

impl Default for MockWorktreeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WorktreeManager for MockWorktreeManager {
    fn create(&self, slug: &str) -> Result<PathBuf> {
        validate_slug(slug)?;
        if *self.fail_create.lock().unwrap() {
            anyhow::bail!("mock: create error");
        }
        {
            let mut created = self.created.lock().unwrap();
            if created.contains(&slug.to_string()) {
                anyhow::bail!("mock: worktree already exists for {}", slug);
            }
            created.push(slug.to_string());
        }
        Ok(PathBuf::from(format!("/tmp/mock-worktrees/{}", slug)))
    }

    fn remove(&self, slug: &str) -> Result<()> {
        let mut created = self.created.lock().unwrap();
        if let Some(pos) = created.iter().position(|s| s == slug) {
            created.remove(pos);
            drop(created);
            Ok(())
        } else {
            anyhow::bail!("mock: no worktree for {}", slug)
        }
    }

    fn exists(&self, slug: &str) -> bool {
        self.created.lock().unwrap().contains(&slug.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_exists_false_for_unknown() {
        let mock = MockWorktreeManager::new();
        assert!(!mock.exists("nonexistent"));
    }

    #[test]
    fn mock_exists_true_after_create() {
        let mock = MockWorktreeManager::new();
        mock.create("my-slug").unwrap();
        assert!(mock.exists("my-slug"));
    }

    #[test]
    fn mock_exists_false_after_remove() {
        let mock = MockWorktreeManager::new();
        mock.create("temp").unwrap();
        mock.remove("temp").unwrap();
        assert!(!mock.exists("temp"));
    }

    #[test]
    fn mock_create_returns_path_with_slug() {
        let mock = MockWorktreeManager::new();
        let path = mock.create("feature-slug").unwrap();
        assert!(path.to_string_lossy().contains("feature-slug"));
    }

    #[test]
    fn mock_create_duplicate_returns_error() {
        let mock = MockWorktreeManager::new();
        mock.create("dup").unwrap();
        assert!(mock.create("dup").is_err());
    }

    #[test]
    fn mock_remove_nonexistent_returns_error() {
        let mock = MockWorktreeManager::new();
        assert!(mock.remove("ghost").is_err());
    }

    #[test]
    fn mock_can_be_set_to_fail_create() {
        let mock = MockWorktreeManager::new();
        mock.set_create_error(true);
        assert!(mock.create("any").is_err());
    }

    #[test]
    fn mock_tracks_created_slugs() {
        let mock = MockWorktreeManager::new();
        mock.create("a").unwrap();
        mock.create("b").unwrap();
        let slugs = mock.created_slugs();
        assert_eq!(slugs, vec!["a", "b"]);
    }

    #[test]
    fn create_rejects_path_traversal() {
        let mock = MockWorktreeManager::new();
        assert!(mock.create("../../../etc").is_err());
    }

    #[test]
    fn create_rejects_slashes() {
        let mock = MockWorktreeManager::new();
        assert!(mock.create("foo/bar").is_err());
    }

    #[test]
    fn create_rejects_empty_slug() {
        let mock = MockWorktreeManager::new();
        assert!(mock.create("").is_err());
    }

    #[test]
    fn exists_returns_false_for_invalid_slug() {
        let mock = MockWorktreeManager::new();
        assert!(!mock.exists("../escape"));
    }

    // #938: the destructive step of `GitWorktreeManager::remove` now routes
    // through the guarded `wipe_worktree` primitive. `guarded_remove` is that
    // exact teardown function, so exercising it with an unsafe root proves the
    // site refuses `/` (and, by the primitive, `$HOME`).
    #[test]
    fn guarded_remove_refuses_root_slash() {
        let result =
            GitWorktreeManager::guarded_remove(Path::new("/etc"), "maestro/x", Path::new("/"));
        assert!(
            matches!(result, Err(TeardownError::UnsafeRoot(_))),
            "expected UnsafeRoot for `/` root, got {result:?}"
        );
    }

    #[test]
    fn guarded_remove_refuses_empty_root() {
        let result =
            GitWorktreeManager::guarded_remove(Path::new("wt"), "maestro/x", Path::new(""));
        assert!(
            matches!(result, Err(TeardownError::UnsafeRoot(_))),
            "expected UnsafeRoot for empty root, got {result:?}"
        );
    }
}

#[cfg(test)]
#[path = "worktree_base_tests.rs"]
mod base_tests;
