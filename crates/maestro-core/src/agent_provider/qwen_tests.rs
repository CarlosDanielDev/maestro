use std::collections::BTreeMap;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::qwen::QwenProvider;
use super::qwen_parser::QwenStreamParser;
use super::types::{AgentError, AgentProvider, AgentProviderEvent, AgentRequest, AgentRunStarted};
use crate::session::types::StreamEvent;

fn request() -> AgentRequest {
    let mut request = AgentRequest::stream_json("test prompt".into(), "qwen-test".into());
    request.permission_mode = Some("bypassPermissions".to_string());
    request.system_prompt_appendix = Some("appendix".to_string());
    request
}

#[test]
fn stream_args_match_qwen_research_contract() {
    let provider = QwenProvider::with_config(
        "qwen",
        vec!["--auth-type".to_string(), "openai".to_string()],
        BTreeMap::new(),
    );
    let args = provider.build_stream_args(&request());
    assert!(
        args.windows(2)
            .any(|w| w == ["--output-format", "stream-json"])
    );
    assert!(args.iter().any(|arg| arg == "--bare"));
    assert!(args.iter().any(|arg| arg == "--include-partial-messages"));
    assert!(args.windows(2).any(|w| w == ["--model", "qwen-test"]));
    assert!(args.windows(2).any(|w| w == ["--approval-mode", "yolo"]));
    assert!(args.windows(2).any(|w| w == ["--auth-type", "openai"]));
    assert!(args.windows(2).any(|w| w
        == [
            "--prompt",
            "Maestro session context:\nappendix\n\nUser task:\ntest prompt"
        ]));
}

#[test]
fn text_args_use_qwen_text_output() {
    let provider = QwenProvider::default();
    let args = provider.build_text_args(&request());
    assert!(args.windows(2).any(|w| w == ["--output-format", "text"]));
    assert!(!args.iter().any(|arg| arg == "--include-partial-messages"));
}

#[test]
fn fixture_maps_to_stream_events() {
    let fixture = include_str!("../../../../tests/fixtures/qwen_output_sample.jsonl");
    let mut parser = QwenStreamParser::default();
    let events: Vec<StreamEvent> = fixture
        .lines()
        .flat_map(|line| parser.parse_line(line))
        .collect();

    assert!(events.iter().any(|event| {
        matches!(
            event,
            StreamEvent::ToolUse {
                tool,
                file_path: Some(path),
                ..
            } if tool == "read_file" && path.ends_with("README.md")
        )
    }));
    assert!(events.iter().any(|event| {
        matches!(
            event,
            StreamEvent::ToolResult {
                tool,
                is_error: false,
            } if tool == "read_file"
        )
    }));
    assert!(events.iter().any(|event| {
        matches!(
            event,
            StreamEvent::AssistantMessage { text }
                if text == "The README title identifies the project as Maestro."
        )
    }));
    assert!(
        events.iter().any(|event| {
            matches!(event, StreamEvent::Completed { cost_usd } if *cost_usd == 0.0)
        })
    );
}

#[test]
fn api_error_text_maps_to_error_even_with_success_result() {
    let mut parser = QwenStreamParser::default();
    let events = parser.parse_line(
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"[API Error: bad gateway]"}]}}"#,
    );

    assert!(matches!(
        events.first(),
        Some(StreamEvent::Error { message }) if message == "[API Error: bad gateway]"
    ));
}

#[tokio::test]
async fn run_streams_events_from_mock_qwen_cli() {
    let temp = tempfile::tempdir().expect("tempdir");
    let qwen = temp.path().join("qwen");
    std::fs::write(
        &qwen,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\ncat \"{}\"\n",
            temp.path().join("argv.txt").display(),
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
                .join("tests/fixtures/qwen_output_sample.jsonl")
                .display()
        ),
    )
    .expect("write qwen mock");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&qwen).expect("metadata").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&qwen, perms).expect("chmod");
    }

    let provider = QwenProvider::new(qwen.to_string_lossy().to_string());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = provider
        .run(request(), tx, CancellationToken::new())
        .await
        .expect("mock qwen run");

    assert_eq!(result.exit_code, Some(0));
    assert!(matches!(
        rx.recv().await,
        Some(AgentProviderEvent::Started(AgentRunStarted {
            process_id: Some(_)
        }))
    ));

    let mut saw_completed = false;
    while let Some(event) = rx.recv().await {
        if matches!(
            event,
            AgentProviderEvent::Stream(StreamEvent::Completed { .. })
        ) {
            saw_completed = true;
            break;
        }
    }
    assert!(saw_completed);

    let argv = std::fs::read_to_string(temp.path().join("argv.txt")).expect("argv");
    assert!(argv.contains("--bare"));
    assert!(argv.contains("--output-format\nstream-json"));
    assert!(argv.contains("--include-partial-messages"));
}

#[tokio::test]
async fn run_text_filters_denylisted_env_vars_before_spawn() {
    // EXEC-4 / TRUST-2: defense in depth at the spawn site, mirroring
    // `fire_rejects_non_maestro_env_vars` in plugins/runner.rs. Even if a
    // denylisted key reached the env map without passing config validation,
    // the spawn site must filter it before the `cmd.envs` call.
    let temp = tempfile::tempdir().expect("tempdir");
    let probe = temp.path().join("env-probe-1029.sh");
    std::fs::write(
        &probe,
        "#!/bin/sh\nprintf 'LD_PRELOAD=[%s]\\n' \"$LD_PRELOAD\"\nprintf 'QWEN_SAFE_VAR=[%s]\\n' \"$QWEN_SAFE_VAR\"\n",
    )
    .expect("write probe script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&probe).expect("metadata").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&probe, perms).expect("chmod");
    }

    let provider = QwenProvider::with_config(
        probe.to_string_lossy().to_string(),
        Vec::new(),
        BTreeMap::from([
            ("LD_PRELOAD".to_string(), "/evil-1029.so".to_string()),
            ("QWEN_SAFE_VAR".to_string(), "safe".to_string()),
        ]),
    );

    // ETXTBSY (os error 26, ExecutableFileBusy): on Linux, exec of a
    // just-written probe can lose a race with the filesystem's copy-up of
    // the new file (overlayfs; seen under llvm-cov CI runners). The stub
    // is written and closed before this point, so a short bounded retry
    // is the documented workaround (rust-lang/rust#109217 class); the
    // denylist assertions below are timing-independent.
    let mut attempt = 0;
    let out = loop {
        match provider.run_text("qwen-test", "probe", None).await {
            Ok(out) => break out,
            Err(AgentError::Spawn { source, .. })
                if source.kind() == std::io::ErrorKind::ExecutableFileBusy && attempt < 5 =>
            {
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            Err(e) => panic!("probe run: {e}"),
        }
    };

    assert!(
        out.stdout.contains("LD_PRELOAD=[]"),
        "denylisted LD_PRELOAD must be filtered, stdout: {}",
        out.stdout
    );
    assert!(
        out.stdout.contains("QWEN_SAFE_VAR=[safe]"),
        "benign var must pass through, stdout: {}",
        out.stdout
    );
}

#[cfg(unix)]
#[tokio::test]
async fn stderr_after_error_result_is_still_an_error() {
    use std::os::unix::fs::PermissionsExt;
    // #1754: only a clean result turns stderr into a warning; an
    // `is_error` result with a clean exit keeps its stderr an error.
    let temp = tempfile::tempdir().expect("tempdir");
    let qwen = temp.path().join("qwen-1754");
    std::fs::write(
        &qwen,
        "#!/bin/sh\necho '{\"type\":\"result\",\"is_error\":true,\"result\":\"boom\"}'\necho 'qwen stderr line' >&2\n",
    )
    .expect("write qwen mock");
    std::fs::set_permissions(&qwen, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let provider = QwenProvider::new(qwen.to_string_lossy().to_string());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let _ = provider.run(request(), tx, CancellationToken::new()).await;

    let mut stderr_as_error = false;
    while let Ok(event) = rx.try_recv() {
        if let AgentProviderEvent::Stream(StreamEvent::Error { message }) = event {
            stderr_as_error |= message == "qwen stderr line";
        }
    }
    assert!(
        stderr_as_error,
        "stderr after an error result stays an error"
    );
}
