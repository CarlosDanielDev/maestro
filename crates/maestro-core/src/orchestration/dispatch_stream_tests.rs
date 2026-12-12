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

/// `[sessions] permission_mode = "acceptEdits"`, nothing else.
fn accept_edits_config(dir: &Path) -> Config {
    sessions_config(dir, "acceptEdits")
}

/// `[sessions] permission_mode = <mode>`, nothing else.
fn sessions_config(dir: &Path, mode: &str) -> Config {
    let toml = dir.join("maestro.toml");
    std::fs::write(
        &toml,
        format!(
            "[project]\nrepo = \"owner/repo\"\n[sessions]\npermission_mode = \"{mode}\"\n\
             [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
             [github]\n[notifications]\n"
        ),
    )
    .unwrap();
    Config::load(&toml).expect("config loads")
}

/// `default-coder`'s shape: the implementer has no mode, so its permission
/// comes from the config, as a `maestro run` session's does.
fn context(dir: &Path, binary: String) -> DispatchContext {
    let config = accept_edits_config(dir);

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
    DispatchContext::new(team, Some(Arc::new(config)), "sonnet")
        .with_provider_factory(factory)
        .in_worktree(dir.to_path_buf())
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

/// One assistant text turn, as the real CLI prints it.
fn text_line(text: &str) -> String {
    serde_json::json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": text}]},
    })
    .to_string()
}

/// A real implementer narrates, calls tools, narrates again and only then
/// prints the JSON result, each in its own assistant message.
#[tokio::test]
async fn team_dispatch_takes_final_json_after_narration() {
    let dir = tempfile::tempdir().unwrap();
    let tool_use = serde_json::json!({
        "type": "assistant",
        "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Read",
            "input": {"file_path": "src/lib.rs"}}]},
    });
    let tool_result = serde_json::json!({
        "type": "user",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t1",
            "content": "fn main() {}", "is_error": false}]},
    });
    let lines = [
        text_line("Reading src/lib.rs first."),
        tool_use.to_string(),
        tool_result.to_string(),
        text_line("Done. Here is the result:"),
        text_line(PAYLOAD),
        r#"{"type":"result","subtype":"success","result":"ok","cost_usd":0.01}"#.to_string(),
    ];
    let quoted: Vec<String> = lines.iter().map(|l| format!("'{l}'")).collect();
    let stub = write_stub(
        dir.path(),
        &format!("printf '%s\\n' {}\n", quoted.join(" ")),
    );
    let ctx = context(dir.path(), stub);

    let result = dispatch_subagent(&ctx, TeamRole::Implementer, "Implement issue #2.").await;

    assert!(
        matches!(result, Ok(SubagentResult::CodeChange { .. })),
        "got: {result:?}"
    );
}

/// A mode's `permission_mode = "default"` passes no flag, so it must not
/// hide the agent's permission (judge nit on #1842): the agent's wins. A
/// real mode permission such as `plan` still wins over the agent's.
#[test]
fn mode_default_permission_falls_back_to_agent() {
    let dir = tempfile::tempdir().unwrap();
    let config = accept_edits_config(dir.path());

    let (_, mode) =
        with_agent_permissions(Some(&config), "", vec![], Some("default".into())).unwrap();
    assert_eq!(mode.as_deref(), Some("acceptEdits"));

    let (_, mode) = with_agent_permissions(Some(&config), "", vec![], Some("plan".into())).unwrap();
    assert_eq!(mode.as_deref(), Some("plan"));
}

/// The argv the real Claude builder makes for a dispatch with these mode
/// settings and this agent config.
fn dispatch_argv(config: &Config, tools: Vec<String>, mode: Option<String>) -> Vec<String> {
    let (tools, mode) = with_agent_permissions(Some(config), "", tools, mode).unwrap();
    let request = build_request(&RoleBinding::default(), "sonnet", "x".into(), tools, mode);
    ClaudeProvider::new("claude").build_stream_args(&request)
}

/// A mode that restricts itself to an allowlist must keep it: the agent's
/// `bypassPermissions` must not replace it (security review on #1842).
#[test]
fn mode_allowlist_is_not_overridden_by_agent_bypass() {
    let dir = tempfile::tempdir().unwrap();
    let config = sessions_config(dir.path(), "bypassPermissions");

    let argv = dispatch_argv(&config, vec!["Read".into()], None);

    assert!(
        argv.windows(2).any(|w| w == ["--allowedTools", "Read"]),
        "argv: {argv:?}"
    );
    assert!(
        !argv.iter().any(|a| a == "bypassPermissions"),
        "argv: {argv:?}"
    );
}

/// What a role with nothing set inherits from its agent's permission mode,
/// per provider. Only modes verified as non-bypass pass through; Claude
/// caps the rest to `acceptEdits`, other providers refuse (#1842 security).
#[test]
fn fallback_never_yields_bypass() {
    let dir = tempfile::tempdir().unwrap();
    // (agent kind, agent mode, outcome). `Inherit(None)` = nothing.
    use Outcome::*;
    let table = [
        ("claude", "bypassPermissions", Inherit(Some("acceptEdits"))),
        ("claude", "BypassPermissions", Inherit(Some("acceptEdits"))),
        ("claude", "yolo", Inherit(Some("acceptEdits"))),
        ("claude", "dontAsk", Inherit(Some("acceptEdits"))),
        ("claude", "auto", Inherit(Some("acceptEdits"))),
        ("claude", "acceptEdits", Inherit(Some("acceptEdits"))),
        ("claude", " AcceptEdits ", Inherit(Some("acceptEdits"))),
        ("claude", "plan", Inherit(Some("plan"))),
        ("codex", "yolo", Refused),
        ("codex", " Yolo ", Refused),
        ("codex", "bypassPermissions", Refused),
        ("codex", "acceptEdits", Inherit(Some("acceptEdits"))),
        ("qwen", "yolo", Refused),
        ("qwen", "YOLO", Refused),
        ("qwen", "bypassPermissions", Refused),
        ("qwen", "plan", Refused),
        ("qwen", "some-new-mode", Refused),
        ("qwen", "acceptEdits", Inherit(Some("acceptEdits"))),
        // Spelled any way, the provider gets the exact value it maps.
        ("qwen", " ACCEPTEDITS ", Inherit(Some("acceptEdits"))),
        // opencode reads no permission mode: never refused, nothing inherited.
        ("opencode", "yolo", Inherit(None)),
        ("opencode", "bypassPermissions", Inherit(None)),
    ];
    for (kind, mode, want) in table {
        let config = agent_config(dir.path(), kind, mode);
        let got = with_agent_permissions(Some(&config), "a", vec![], None);
        let got = match got {
            Ok((_, inherited)) => Inherit(inherited.as_deref().map(str::to_owned)),
            Err(_) => Refused,
        };
        let expected = match want {
            Inherit(m) => Inherit(m.map(str::to_owned)),
            Refused => Refused,
        };
        assert_eq!(got, expected, "{kind}/{mode:?}");
        if let ("claude", Inherit(Some(want))) = (kind, want) {
            // The real argv builder carries exactly the inherited mode.
            let argv = dispatch_argv(&config, vec![], None);
            assert!(
                argv.windows(2).any(|w| w == ["--permission-mode", want]),
                "{kind}/{mode}: {argv:?}"
            );
        }
    }
}

#[derive(Debug, PartialEq)]
enum Outcome<T> {
    Inherit(Option<T>),
    Refused,
}

/// One agent `a` of this kind, with this permission mode.
fn agent_config(dir: &Path, kind: &str, mode: &str) -> Config {
    let toml = dir.join("maestro.toml");
    std::fs::write(
        &toml,
        format!(
            "[project]\nrepo = \"owner/repo\"\n[sessions]\n\
             [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
             [github]\n[notifications]\n[agents]\ndefault = \"a\"\n\
             [agents.a]\nkind = \"{kind}\"\ncommand = \"{kind}\"\npermission_mode = \"{mode}\"\n"
        ),
    )
    .unwrap();
    Config::load(&toml).expect("config loads")
}

/// A codex agent in `yolo` gives a role with nothing set no permission:
/// the dispatch is refused before the agent is spawned.
#[tokio::test]
async fn fallback_never_yields_codex_yolo() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("spawned");
    let stub = write_stub(dir.path(), &format!("touch '{}'\n", marker.display()));
    let mut ctx = context(dir.path(), stub);
    ctx.config = Some(Arc::new(agent_config(dir.path(), "codex", "yolo")));
    for binding in ctx.team.bindings.values_mut() {
        binding.agent = "a".into();
    }
    let stub_provider = ctx.factory.provider_for_agent_id("claude");
    ctx.factory = AgentProviderFactory::default()
        .with_agent_providers(HashMap::from([("a".to_string(), stub_provider)]));

    let err = dispatch_subagent(&ctx, TeamRole::Implementer, "x")
        .await
        .expect_err("a yolo agent must not run a role with nothing set");

    let text = err.to_string();
    assert!(
        text.contains("`a`") && text.contains("yolo") && text.contains("permission_mode"),
        "got: {text}"
    );
    assert!(!marker.exists(), "the agent was spawned: {text}");
}
