//! #1519: team dispatch rides the stream-json transport the session path
//! uses. A `claude` stub answers like the real CLI — stream-json lines only
//! when asked for `--output-format stream-json`, plain text otherwise — so
//! the real argv builder, the real parser and `drive_provider` meet here
//! with no canned `SchedulerRunner` in between.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::agent_provider::ClaudeProvider;
use crate::orchestration::team::SourceTier;
use crate::orchestration::types::Primitive;
use crate::session::parser::parse_stream_line;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const PAYLOAD: &str =
    r#"{"kind":"code-change","files_touched":["src/lib.rs"],"summary":"done","commit_sha":null}"#;

/// The line the real CLI prints for an assistant text turn.
fn assistant_line() -> String {
    serde_json::json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": PAYLOAD}]},
    })
    .to_string()
}

fn write_stub(dir: &Path, body: &str) -> String {
    let script = dir.join("claude-1519.sh");
    std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

/// Records its argv to `argv.txt`, then answers like the real CLI.
fn cli_like_stub(dir: &Path) -> String {
    let argv = dir.join("argv.txt");
    let result = r#"{"type":"result","subtype":"success","result":"ok","cost_usd":0.01}"#;
    write_stub(
        dir,
        &format!(
            "printf '%s\\n' \"$@\" > '{argv}'\n\
             case \" $* \" in\n\
             *' stream-json '*) printf '%s\\n' '{assistant}' '{result}' ;;\n\
             *) printf '%s\\n' '{PAYLOAD}' ;;\n\
             esac\n",
            argv = argv.display(),
            assistant = assistant_line(),
        ),
    )
}

/// `default-coder`'s shape: the implementer has no mode, so its permission
/// comes from the config, as a `maestro run` session's does.
fn context(dir: &Path, binary: String) -> DispatchContext {
    let toml = dir.join("maestro.toml");
    std::fs::write(
        &toml,
        "[project]\nrepo = \"owner/repo\"\n[sessions]\npermission_mode = \"acceptEdits\"\n\
         [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
         [github]\n[notifications]\n",
    )
    .unwrap();
    let config = Config::load(&toml).expect("config loads");

    let mut bindings = HashMap::new();
    bindings.insert(
        TeamRole::Implementer,
        RoleBinding {
            agent: "claude".into(),
            ..RoleBinding::default()
        },
    );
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
    DispatchContext::new(team, Some(Arc::new(config)), "sonnet").with_provider_factory(factory)
}

#[tokio::test]
async fn team_dispatch_receives_assistant_message() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path(), cli_like_stub(dir.path()));

    let result = dispatch_subagent(&ctx, TeamRole::Implementer, "Implement issue #2.").await;

    assert_eq!(
        result.expect("dispatch succeeds"),
        SubagentResult::CodeChange {
            files_touched: vec!["src/lib.rs".into()],
            summary: "done".into(),
            commit_sha: None,
        }
    );
}

#[tokio::test]
async fn team_dispatch_uses_stream_json_contract() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path(), cli_like_stub(dir.path()));

    // Parser side: the line the CLI prints maps to an assistant message.
    assert!(
        parse_stream_line(&assistant_line())
            .iter()
            .any(|e| matches!(e, StreamEvent::AssistantMessage { text } if text == PAYLOAD)),
        "parser no longer maps the CLI's assistant line"
    );

    let result = dispatch_subagent(&ctx, TeamRole::Implementer, "Implement issue #2.").await;

    // Argv side: the real builder asked the CLI for stream-json.
    let argv = std::fs::read_to_string(dir.path().join("argv.txt")).expect("stub ran");
    let argv: Vec<&str> = argv.lines().collect();
    assert!(
        argv.windows(2)
            .any(|w| w == ["--output-format", "stream-json"]),
        "dispatch argv: {argv:?}"
    );
    assert!(result.is_ok(), "drive_provider refused it: {result:?}");
}

#[tokio::test]
async fn team_dispatch_error_names_provider_failure() {
    let dir = tempfile::tempdir().unwrap();

    // Silent crash: no stdout, no stderr, exit 3.
    let ctx = context(dir.path(), write_stub(dir.path(), "exit 3\n"));
    let err = dispatch_subagent(&ctx, TeamRole::Implementer, "x")
        .await
        .expect_err("a crashed provider fails the dispatch");
    let text = err.to_string();
    assert!(matches!(err, SubagentError::Provider(_)), "got: {text}");
    assert!(
        text.contains("claude") && text.contains("exit"),
        "got: {text}"
    );
    assert!(text.contains('3'), "got: {text}");
    assert!(!text.contains("malformed parser output"), "got: {text}");

    // A crash that explains itself on stderr: the reason reaches the error.
    let ctx = context(
        dir.path(),
        write_stub(dir.path(), "echo 'auth token expired' >&2\nexit 1\n"),
    );
    let err = dispatch_subagent(&ctx, TeamRole::Implementer, "x")
        .await
        .expect_err("a failed provider fails the dispatch");
    assert!(err.to_string().contains("auth token expired"), "got: {err}");
}
