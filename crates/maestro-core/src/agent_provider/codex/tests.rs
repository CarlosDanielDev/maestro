use std::collections::BTreeMap;
use std::path::PathBuf;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::*;

fn request() -> AgentRequest {
    let mut request = AgentRequest::stream_json("test prompt".into(), "gpt-5.4-codex".into());
    request.cwd = Some(PathBuf::from("/tmp/worktree"));
    request.images = vec![PathBuf::from("a.png"), PathBuf::from("b.jpg")];
    request.permission_mode = Some("bypassPermissions".to_string());
    request.system_prompt_appendix = Some("appendix".to_string());
    request
}

#[test]
fn stream_args_match_codex_exec_contract() {
    let provider = CodexProvider::with_config(
        "codex",
        Some("workspace-write".to_string()),
        Some(true),
        Some("work".to_string()),
        BTreeMap::from([(
            "approval_policy".to_string(),
            toml::Value::String("never".to_string()),
        )]),
        vec!["--reasoning-effort".to_string(), "high".to_string()],
        BTreeMap::new(),
        Some(true),
    );

    let args = provider.build_stream_args(&request());
    assert_eq!(args[0], "exec");
    assert!(args.iter().any(|arg| arg == "--json"));
    assert!(args.iter().any(|arg| arg == "--yolo"));
    assert!(args.windows(2).any(|w| w == ["--model", "gpt-5.4-codex"]));
    assert!(
        args.windows(2)
            .any(|w| w == ["--sandbox", "workspace-write"])
    );
    assert!(args.windows(2).any(|w| w == ["--cd", "/tmp/worktree"]));
    assert!(args.iter().any(|arg| arg == "--ephemeral"));
    assert!(args.windows(2).any(|w| w == ["--profile", "work"]));
    assert!(
        args.windows(2)
            .any(|w| w == ["--config", "approval_policy=\"never\""])
    );
    assert!(args.windows(2).any(|w| w == ["--image", "a.png"]));
    assert!(args.windows(2).any(|w| w == ["--image", "b.jpg"]));
    assert!(args.windows(2).any(|w| w == ["--reasoning-effort", "high"]));
    assert!(!args.iter().any(|arg| arg == "--full-auto"));
    assert_eq!(
        &args[args.len() - 2..],
        [
            "--",
            "Maestro session context:\nappendix\n\nUser task:\ntest prompt"
        ]
    );
}

#[test]
fn default_permission_mode_does_not_emit_yolo() {
    let provider = CodexProvider::default();
    let mut request = request();
    request.permission_mode = Some("default".to_string());

    let args = provider.build_stream_args(&request);

    assert!(!args.iter().any(|arg| arg == "--yolo"));
}

#[tokio::test]
async fn run_streams_events_from_mock_codex_cli_and_records_process_context() {
    let temp = tempfile::tempdir().expect("tempdir");
    let worktree = tempfile::tempdir().expect("worktree");
    let codex = mock_codex_path();
    make_executable(&codex);
    let stdout = temp.path().join("stdout.jsonl");
    std::fs::write(&stdout, codex_fixture_jsonl()).expect("write codex stdout fixture");

    let provider = CodexProvider::with_config(
        codex.to_string_lossy().to_string(),
        None,
        None,
        None,
        BTreeMap::new(),
        Vec::new(),
        BTreeMap::from([
            (
                "MAESTRO_MOCK_CODEX_ARGV".to_string(),
                temp.path().join("argv.txt").display().to_string(),
            ),
            (
                "MAESTRO_MOCK_CODEX_CWD".to_string(),
                temp.path().join("cwd.txt").display().to_string(),
            ),
            (
                "MAESTRO_MOCK_CODEX_STDERR".to_string(),
                "codex stderr line".to_string(),
            ),
            (
                "MAESTRO_MOCK_CODEX_STDOUT_FILE".to_string(),
                stdout.display().to_string(),
            ),
        ]),
        None,
    );
    let mut request = request();
    request.cwd = Some(worktree.path().to_path_buf());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = provider
        .run(request, tx, CancellationToken::new())
        .await
        .expect("mock codex run");

    assert_eq!(result.exit_code, Some(0));
    assert!(matches!(
        rx.recv().await,
        Some(AgentProviderEvent::Started(AgentRunStarted {
            process_id: Some(_)
        }))
    ));

    let mut saw_message = false;
    let mut saw_stderr = false;
    let mut saw_completed = false;
    while let Some(event) = rx.recv().await {
        match event {
            AgentProviderEvent::Stream(StreamEvent::AssistantMessage { text })
                if text == "Done." =>
            {
                saw_message = true;
            }
            // #1754: stderr after a successful run is a warning, not an error.
            AgentProviderEvent::Stream(StreamEvent::Warning { code, message })
                if code == crate::agent_provider::STDERR_AFTER_RESULT_CODE
                    && message == "codex stderr line" =>
            {
                saw_stderr = true;
            }
            AgentProviderEvent::Stream(StreamEvent::Completed { .. }) => {
                saw_completed = true;
            }
            _ => {}
        }
        if saw_message && saw_stderr && saw_completed {
            break;
        }
    }

    assert!(saw_message);
    assert!(saw_stderr);
    assert!(saw_completed);

    let argv = std::fs::read_to_string(temp.path().join("argv.txt")).expect("argv");
    assert!(argv.contains("exec\n"));
    assert!(argv.contains("--json\n"));
    assert!(argv.contains("--yolo\n"));
    assert!(argv.contains("--model\ngpt-5.4-codex"));
    assert!(argv.contains("--sandbox\nworkspace-write"));
    assert!(argv.contains("--cd\n"));
    assert!(argv.contains("--image\na.png"));
    assert!(argv.contains("--image\nb.jpg"));
    let recorded_cwd = PathBuf::from(
        std::fs::read_to_string(temp.path().join("cwd.txt"))
            .expect("cwd")
            .trim(),
    )
    .canonicalize()
    .expect("recorded cwd canonicalizes");
    let expected_cwd = worktree
        .path()
        .canonicalize()
        .expect("worktree canonicalizes");
    assert_eq!(recorded_cwd, expected_cwd);
}

#[tokio::test]
async fn run_returns_session_error_on_nonzero_exit() {
    let codex = mock_codex_path();
    make_executable(&codex);

    let provider = CodexProvider::with_config(
        codex.to_string_lossy().to_string(),
        None,
        None,
        None,
        BTreeMap::new(),
        Vec::new(),
        BTreeMap::from([
            (
                "MAESTRO_MOCK_CODEX_STDERR".to_string(),
                "auth failed".to_string(),
            ),
            ("MAESTRO_MOCK_CODEX_EXIT".to_string(), "42".to_string()),
        ]),
        None,
    );
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut request = request();
    request.cwd = None;
    let err = provider
        .run(request, tx, CancellationToken::new())
        .await
        .expect_err("nonzero exit should fail");

    // #1754: the stderr of a failed run stays an error, never a warning.
    let mut stderr_as_error = false;
    while let Ok(event) = rx.try_recv() {
        if let AgentProviderEvent::Stream(StreamEvent::Error { message }) = event {
            stderr_as_error |= message == "auth failed";
        }
    }
    assert!(stderr_as_error, "stderr of a failed run is an Error event");

    assert!(
        err.to_string().contains("auth failed"),
        "unexpected error: {err}"
    );
    assert!(err.to_string().contains("codex exited with status"));
}

#[tokio::test]
async fn health_check_runs_version_and_json_preflight() {
    let temp = tempfile::tempdir().expect("tempdir");
    let codex = mock_codex_path();
    make_executable(&codex);

    let provider = CodexProvider::with_config(
        codex.to_string_lossy().to_string(),
        None,
        None,
        None,
        BTreeMap::new(),
        Vec::new(),
        BTreeMap::from([
            (
                "MAESTRO_MOCK_CODEX_ARGV".to_string(),
                temp.path().join("health-argv.txt").display().to_string(),
            ),
            (
                "MAESTRO_MOCK_CODEX_VERSION".to_string(),
                "codex 1.2.3".to_string(),
            ),
        ]),
        None,
    );
    let health = provider.health_check().await.expect("health check");

    assert!(health.available);
    assert_eq!(health.version.as_deref(), Some("codex 1.2.3"));
    assert!(health.message.contains("exec --json preflight passed"));
    let argv = std::fs::read_to_string(temp.path().join("health-argv.txt")).expect("argv");
    assert!(argv.contains("exec\n"));
    assert!(argv.contains("--json\n"));
}

fn codex_fixture_jsonl() -> &'static str {
    r#"{"type":"thread.started","thread_id":"t1"}
{"type":"item.completed","item":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Done."}]}}
{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":2}}"#
}

fn mock_codex_path() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("tests/fixtures/mock-codex-cli.sh")
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;

    let mut perms = std::fs::metadata(path).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).expect("chmod");
}

#[cfg(not(unix))]
fn make_executable(_path: &std::path::Path) {}
