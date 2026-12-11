//! Headless (one-shot subprocess) transport for the Claude CLI.
//!
//! This is the unchanged spawn logic relocated verbatim from the former
//! `src/agent_provider/claude.rs` as part of the `ClaudeTransport` split
//! (issue #748). Behaviour is preserved bit-for-bit — see RUST-GUARDRAILS.md
//! §5 (subprocess lifecycle): explicit pipes, `child.wait()`, and
//! `child.kill().await` on cancel are all identical to the pre-refactor path.
//!
//! Functions take `binary` and `provider_id` as parameters instead of reading
//! them from `&self`; the thin inherent methods on `ClaudeProvider` (in
//! `mod.rs`) supply those values.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agent_provider::types::{
    AgentError, AgentHealthCheck, AgentOutputFormat, AgentProviderEvent, AgentProviderId,
    AgentRequest, AgentRunResult, AgentRunStarted, AgentTextOutput,
};
use crate::session::parser::{extract_session_id, is_error_result, parse_stream_line};
use crate::session::types::StreamEvent;

pub(super) fn build_stream_args(request: &AgentRequest) -> Vec<String> {
    let mut args = vec![
        "--print".to_string(),
        "--verbose".to_string(),
        "--output-format".to_string(),
        "stream-json".to_string(),
        "--model".to_string(),
        request.model.clone(),
    ];

    // Resume an existing conversation (#751). The id is validated by
    // `extract_session_id` (UUID charset) before it ever lands here.
    if let Some(id) = request.resume_session_id.as_deref()
        && !id.is_empty()
    {
        args.push("--resume".to_string());
        args.push(id.to_string());
    }

    if let Some(mode) = request.permission_mode.as_deref()
        && !mode.is_empty()
        && mode != "default"
    {
        args.push("--permission-mode".to_string());
        args.push(mode.to_string());
    }

    if !request.allowed_tools.is_empty() {
        args.push("--allowedTools".to_string());
        args.push(request.allowed_tools.join(","));
    }

    if let Some(appendix) = request.system_prompt_appendix.as_ref() {
        args.push("--append-system-prompt".to_string());
        args.push(appendix.clone());
    }

    // `--` ends option parsing: a prompt starting with `-` stays a prompt.
    args.extend(["--".to_string(), request.prompt.clone()]);
    args
}

pub(super) fn build_text_args(request: &AgentRequest) -> Vec<String> {
    let mut args = vec![
        "--print".to_string(),
        "--output-format".to_string(),
        "text".to_string(),
    ];
    if !request.model.trim().is_empty() {
        args.push("--model".to_string());
        args.push(request.model.clone());
    }
    args.extend(["-p", "--"].map(String::from));
    args.push(request.prompt.clone());
    args
}

pub(super) async fn run_text(
    binary: &str,
    provider_id: &str,
    model: &str,
    prompt: &str,
    cwd: Option<&Path>,
) -> Result<AgentTextOutput, AgentError> {
    let request = AgentRequest::text(
        prompt.to_string(),
        model.to_string(),
        cwd.map(PathBuf::from),
    );
    let mut cmd = Command::new(binary);
    cmd.args(build_text_args(&request));
    if let Some(cwd) = request.cwd.as_ref() {
        cmd.current_dir(cwd);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = cmd.output().await.map_err(|source| AgentError::Spawn {
        provider_id: provider_id.to_string(),
        source,
    })?;

    Ok(AgentTextOutput {
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        status_success: output.status.success(),
    })
}

pub(super) fn health_check_blocking(binary: &str, provider_id: &str) -> AgentHealthCheck {
    match std::process::Command::new(binary).arg("--version").output() {
        Ok(out) if out.status.success() => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            AgentHealthCheck {
                provider_id: AgentProviderId::new(provider_id),
                available: true,
                version: Some(version.clone()),
                message: version,
            }
        }
        Ok(out) => AgentHealthCheck {
            provider_id: AgentProviderId::new(provider_id),
            available: false,
            version: None,
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        },
        Err(_) => AgentHealthCheck {
            provider_id: AgentProviderId::new(provider_id),
            available: false,
            version: None,
            message: "not installed".to_string(),
        },
    }
}

pub(super) async fn health_check(
    binary: &str,
    provider_id: &str,
) -> Result<AgentHealthCheck, AgentError> {
    match Command::new(binary).arg("--version").output().await {
        Ok(out) if out.status.success() => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Ok(AgentHealthCheck {
                provider_id: AgentProviderId::new(provider_id),
                available: true,
                version: Some(version.clone()),
                message: version,
            })
        }
        Ok(out) => Ok(AgentHealthCheck {
            provider_id: AgentProviderId::new(provider_id),
            available: false,
            version: None,
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        }),
        Err(source) => Err(AgentError::Spawn {
            provider_id: provider_id.to_string(),
            source,
        }),
    }
}

pub(super) async fn run(
    binary: &str,
    provider_id: &str,
    request: AgentRequest,
    events: mpsc::UnboundedSender<AgentProviderEvent>,
    cancel: CancellationToken,
) -> Result<AgentRunResult, AgentError> {
    super::permission_guard::check(&request)?;
    let mut cmd = Command::new(binary);
    match request.output_format {
        AgentOutputFormat::StreamJson => {
            cmd.args(build_stream_args(&request));
        }
        AgentOutputFormat::Text => {
            cmd.args(build_text_args(&request));
        }
    }
    if let Some(cwd) = request.cwd.as_ref() {
        cmd.current_dir(cwd);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // The agent child must never outlive maestro unnoticed (#1139): a
    // dropped handle kills it, and on unix it leads its own process group
    // so kill paths can reach its whole group.
    cmd.kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(target_os = "linux")]
    {
        // PR_SET_PDEATHSIG closes the gap a process group cannot: when
        // maestro dies (even via SIGKILL), the kernel SIGKILLs the agent.
        // It is set pre-exec in the child; if the parent already died
        // between fork and prctl, the child kills itself instead of
        // leaking. pdeathsig tracks the forking thread, which on tokio is
        // a long-lived worker that only exits with the whole process.
        let parent_pid = std::process::id() as libc::pid_t;
        // SAFETY: pre_exec installs a closure that runs in the freshly
        // forked child before exec; the closure only calls prctl, getppid
        // and kill — plain syscalls with no memory effects, and the
        // self-kill only signals this child process.
        #[allow(unsafe_code)]
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent_pid {
                    libc::kill(libc::getpid(), libc::SIGKILL);
                }
                Ok(())
            });
        }
    }

    let mut child = cmd.spawn().map_err(|source| AgentError::Spawn {
        provider_id: provider_id.to_string(),
        source,
    })?;
    let process_id = child.id();
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AgentError::Stream("No stdout from claude CLI".to_string()))?;
    let stderr = child.stderr.take();

    let _ = events.send(AgentProviderEvent::Started(AgentRunStarted { process_id }));

    let stdout_events = events.clone();
    let stdout_task = tokio::spawn(async move {
        let reader = BufReader::new(stdout);
        let mut lines = reader.lines();
        let mut got_result = false;
        // A result line the CLI did not mark failed (#1754).
        let mut clean_result = false;
        // First session id on the stream wins (#751) — claude emits it on the
        // system/init line and repeats it on the terminal result line.
        let mut session_id: Option<String> = None;

        while let Ok(Some(line)) = lines.next_line().await {
            if session_id.is_none() {
                session_id = extract_session_id(&line);
                if let Some(id) = &session_id {
                    crate::agent_provider::send_session_bound(&stdout_events, id);
                }
            }
            let parsed = parse_stream_line(&line);
            for event in parsed {
                if matches!(event, StreamEvent::Completed { .. }) {
                    got_result = true;
                    clean_result = !is_error_result(&line);
                }
                let _ = stdout_events.send(AgentProviderEvent::Stream(event));
            }
        }

        if !got_result {
            crate::agent_provider::send_no_result_completed(&stdout_events);
        }
        (session_id, clean_result)
    });

    let stderr_task = stderr.map(|stderr| {
        tokio::spawn(async move {
            let reader = BufReader::new(stderr);
            let mut lines = reader.lines();
            let mut stderr_buf = String::new();

            while let Ok(Some(line)) = lines.next_line().await {
                if !line.trim().is_empty() {
                    if !stderr_buf.is_empty() {
                        stderr_buf.push('\n');
                    }
                    stderr_buf.push_str(&line);
                }
            }
            stderr_buf
        })
    });

    let status = tokio::select! {
        _ = cancel.cancelled() => {
            // #1139: the whole group goes down with the cancel — the CLI's
            // own children (background Bash, nested processes) must not
            // survive it.
            #[cfg(unix)]
            if let Some(pid) = child.id() {
                // SAFETY: killpg on the group we created at spawn (the child
                // leads it, so pgid == pid); ESRCH when already gone is fine
                // to ignore.
                #[allow(unsafe_code)]
                unsafe {
                    libc::killpg(pid as libc::pid_t, libc::SIGKILL);
                }
            }
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(AgentError::Cancelled {
                provider_id: provider_id.to_string(),
            });
        }
        status = child.wait() => status.map_err(|err| AgentError::Stream(err.to_string()))?,
    };

    let (session_id, clean_result) = stdout_task.await.unwrap_or((None, false));
    let stderr_buf = match stderr_task {
        Some(task) => task.await.unwrap_or_default(),
        None => String::new(),
    };

    crate::agent_provider::send_stderr(&events, &stderr_buf, clean_result && status.success());

    if !status.success() && !stderr_buf.is_empty() {
        return Err(AgentError::FailedStatus {
            provider_id: provider_id.to_string(),
            status: status.to_string(),
            stderr: stderr_buf,
        });
    }

    Ok(AgentRunResult {
        exit_code: status.code(),
        session_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> AgentRequest {
        let mut request = AgentRequest::stream_json("test prompt".into(), "claude-sonnet".into());
        request.permission_mode = Some("bypassPermissions".to_string());
        request.allowed_tools = vec!["Read".to_string(), "Write".to_string()];
        request.system_prompt_appendix = Some("appendix".to_string());
        request
    }

    #[test]
    fn stream_args_match_existing_claude_contract() {
        let args = build_stream_args(&request());
        assert_eq!(args[0], "--print");
        assert!(args.iter().any(|arg| arg == "--verbose"));
        assert!(
            args.windows(2)
                .any(|w| w == ["--output-format", "stream-json"])
        );
        assert!(args.windows(2).any(|w| w == ["--model", "claude-sonnet"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--permission-mode", "bypassPermissions"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--allowedTools", "Read,Write"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--append-system-prompt", "appendix"])
        );
        assert_eq!(&args[args.len() - 2..], ["--", "test prompt"]);
    }

    #[test]
    fn resume_session_id_adds_resume_flag() {
        let mut request = request();
        request.resume_session_id = Some("abc-123".to_string());
        let args = build_stream_args(&request);
        assert!(
            args.windows(2).any(|w| w == ["--resume", "abc-123"]),
            "got: {args:?}"
        );

        request.resume_session_id = None;
        let args = build_stream_args(&request);
        assert!(!args.iter().any(|a| a == "--resume"), "got: {args:?}");
    }

    #[test]
    fn default_permission_mode_is_excluded() {
        let mut request = request();
        request.permission_mode = Some("default".to_string());
        let args = build_stream_args(&request);
        assert!(!args.iter().any(|arg| arg == "--permission-mode"));
    }
}
