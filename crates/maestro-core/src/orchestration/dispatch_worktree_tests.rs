//! #1520: a team subagent runs in its issue's worktree, never in the
//! checkout maestro was started in. A `claude` stub records the directory
//! it was spawned in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::agent_provider::ClaudeProvider;
use crate::orchestration::team::SourceTier;
use crate::orchestration::types::Primitive;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Writes its cwd to `<dir>/cwd.txt`, then answers a valid implementer result.
fn pwd_stub(dir: &Path) -> String {
    let payload = r#"{"kind":"code-change","files_touched":[],"summary":"done","commit_sha":null}"#;
    let assistant = serde_json::json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": payload}]},
    });
    let result = r#"{"type":"result","subtype":"success","result":"ok","cost_usd":0.01}"#;
    let script = dir.join("claude-1520.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\npwd -P > '{cwd}'\nprintf '%s\\n' '{assistant}' '{result}'\n",
            cwd = dir.join("cwd.txt").display(),
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

/// `[sessions] permission_mode = "acceptEdits"`, so headless claude may run.
fn config(dir: &Path) -> Config {
    let toml = dir.join("maestro.toml");
    std::fs::write(
        &toml,
        "[project]\nrepo = \"owner/repo\"\n[sessions]\npermission_mode = \"acceptEdits\"\n\
         [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
         [github]\n[notifications]\n",
    )
    .unwrap();
    Config::load(&toml).expect("config loads")
}

fn context(dir: &Path) -> DispatchContext {
    let binary = pwd_stub(dir);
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
    let provider: Arc<dyn AgentProvider> = Arc::new(ClaudeProvider::new(binary));
    let factory = AgentProviderFactory::default()
        .with_agent_providers(HashMap::from([("claude".to_string(), provider)]));
    DispatchContext::new(team, Some(Arc::new(config(dir))), "sonnet").with_provider_factory(factory)
}

#[tokio::test]
async fn team_dispatch_never_runs_in_main_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let worktree = dir.path().join("worktree");
    std::fs::create_dir(&worktree).unwrap();
    let cwd_file = dir.path().join("cwd.txt");

    // No worktree: refused before anything is spawned.
    let ctx = context(dir.path());
    let err = dispatch_subagent(&ctx, TeamRole::Implementer, "x")
        .await
        .expect_err("dispatch without a worktree must refuse");
    assert!(err.to_string().contains("worktree"), "{err}");
    assert!(
        !cwd_file.exists(),
        "a subagent was spawned without a worktree"
    );

    // With one: the subagent runs in it.
    let ctx = context(dir.path()).in_worktree(worktree.clone());
    dispatch_subagent(&ctx, TeamRole::Implementer, "x")
        .await
        .expect("dispatch in the worktree succeeds");
    let cwd = std::fs::read_to_string(&cwd_file).expect("stub ran");
    assert_eq!(Path::new(cwd.trim()), worktree.canonicalize().unwrap());
}
