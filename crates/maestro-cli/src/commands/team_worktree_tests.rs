//! #1520: a failed team subagent leaves the checkout maestro was started in
//! byte-identical; what it wrote is kept on its issue branch and the run
//! says where. A `claude` stub edits `todo.py` in its cwd, then answers
//! with prose instead of the role's JSON, so the implementer fails.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::run_in_issue_worktree;
use crate::agent_provider::{AgentProvider, AgentProviderFactory, ClaudeProvider};
use crate::config::Config;
use crate::orchestration::dispatch::DispatchContext;
use crate::orchestration::team::{ResolvedTeam, RoleBinding, SourceTier};
use crate::orchestration::types::{Primitive, TeamRole};
use crate::session::worktree::GitWorktreeManager;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

const TODO: &str = "print('todo')\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git must be on PATH");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A project like `maestro init` leaves it: one commit, `.maestro/` ignored.
fn project() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(repo.path().join("todo.py"), TODO).unwrap();
    std::fs::write(repo.path().join(".gitignore"), ".maestro/\n").unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.email", "ci@example.com"],
        &["config", "user.name", "CI"],
        &["add", "-A"],
        &["commit", "-q", "-m", "init"],
    ] {
        git(repo.path(), args);
    }
    repo
}

/// Edits `todo.py` in its cwd, marks that it ran, then fails the role
/// contract (prose, not JSON).
fn editing_stub(dir: &Path) -> String {
    let assistant = serde_json::json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": "I could not finish."}]},
    });
    let result = r#"{"type":"result","subtype":"success","result":"ok","cost_usd":0.01}"#;
    let script = dir.join("claude-1520.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ntouch '{ran}'\necho 'def add(): pass' >> todo.py\n\
             printf '%s\\n' '{assistant}' '{result}'\n",
            ran = dir.join("ran").display(),
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

fn context(dir: &Path) -> DispatchContext {
    let toml = dir.join("maestro.toml");
    std::fs::write(
        &toml,
        "[project]\nrepo = \"owner/repo\"\n[sessions]\npermission_mode = \"acceptEdits\"\n\
         [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
         [github]\n[notifications]\n",
    )
    .unwrap();
    let config = Config::load(&toml).expect("config loads");
    let bindings = HashMap::from([(
        TeamRole::Implementer,
        RoleBinding {
            agent: "claude".into(),
            ..RoleBinding::default()
        },
    )]);
    let team = ResolvedTeam {
        name: "default-coder".into(),
        primitive: Primitive::Pipeline,
        min_agents: vec!["claude".into()],
        bindings,
        source_tier: SourceTier::BuiltIn,
    };
    let provider: Arc<dyn AgentProvider> = Arc::new(ClaudeProvider::new(editing_stub(dir)));
    let factory = AgentProviderFactory::default()
        .with_agent_providers(HashMap::from([("claude".to_string(), provider)]));
    DispatchContext::new(team, Some(Arc::new(config)), "sonnet").with_provider_factory(factory)
}

#[tokio::test]
async fn failed_team_run_leaves_checkout_clean() {
    let (repo, stub_dir) = (project(), tempfile::tempdir().unwrap());
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());

    let (result, _) =
        run_in_issue_worktree(&worktrees, context(stub_dir.path()), Primitive::Pipeline, 7).await;

    assert!(stub_dir.path().join("ran").exists(), "the subagent ran");
    let reason = result.expect_err("the implementer broke its contract");
    assert!(reason.contains("Implementer failed"), "{reason}");
    assert_eq!(git(repo.path(), &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(repo.path().join("todo.py")).unwrap(),
        TODO
    );
}

#[tokio::test]
async fn failed_team_run_reports_side_effects() {
    let (repo, stub_dir) = (project(), tempfile::tempdir().unwrap());
    let worktrees = GitWorktreeManager::new(repo.path().to_path_buf());

    let (_, notice) =
        run_in_issue_worktree(&worktrees, context(stub_dir.path()), Primitive::Pipeline, 7).await;

    assert_eq!(
        notice.as_deref(),
        Some(
            "saved 1 uncommitted file locally on maestro/issue-7, not pushed \
             — run `git push -u origin maestro/issue-7` to share"
        )
    );
    let kept = git(repo.path(), &["show", "maestro/issue-7:todo.py"]);
    assert_eq!(
        kept,
        format!("{TODO}def add(): pass\n"),
        "the edit is on the branch"
    );
    assert!(!repo.path().join(".maestro/worktrees/issue-7").exists());
}

#[tokio::test]
async fn team_run_without_a_worktree_refuses_before_spawn() {
    let (not_a_repo, stub_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let worktrees = GitWorktreeManager::new(not_a_repo.path().to_path_buf());

    let (result, notice) =
        run_in_issue_worktree(&worktrees, context(stub_dir.path()), Primitive::Pipeline, 7).await;

    let reason = result.expect_err("no worktree, no run");
    assert!(reason.contains("git worktree"), "{reason}");
    assert!(!stub_dir.path().join("ran").exists(), "nothing was spawned");
    assert_eq!(notice, None);
}
