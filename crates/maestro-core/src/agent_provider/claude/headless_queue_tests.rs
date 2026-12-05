//! Headless signals the Interaction queue relies on (#1665): the id is
//! bound in-stream, before `run` returns, and a stream that ends without a
//! result line is marked so the synthetic `Completed` reads as a failure.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agent_provider::types::{AgentProviderEvent, AgentRequest};
use crate::session::manager::{SESSION_BOUND_CODE, TURN_NO_RESULT_CODE};
use crate::session::types::StreamEvent;

const ID: &str = "e2e00000-0000-0000-0000-000000001665";

fn stub(dir: &std::path::Path, body: &str) -> String {
    let script = dir.join("stub-1665.sh");
    std::fs::write(&script, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

fn init_line() -> String {
    format!(r#"echo '{{"type":"system","subtype":"init","session_id":"{ID}"}}'"#)
}

/// Stream events until `Completed` (5 s budget); `run` may still be pending.
async fn events_until_completed(
    rx: &mut mpsc::UnboundedReceiver<AgentProviderEvent>,
) -> Vec<StreamEvent> {
    let mut seen = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("Completed in time")
            .expect("channel open until Completed");
        if let AgentProviderEvent::Stream(event) = event {
            let done = matches!(event, StreamEvent::Completed { .. });
            seen.push(event);
            if done {
                return seen;
            }
        }
    }
}

fn request() -> AgentRequest {
    let mut request = AgentRequest::stream_json("hi".into(), "m".into());
    request.permission_mode = Some("acceptEdits".to_string());
    request
}

fn is_code(event: &StreamEvent, want: &str) -> bool {
    matches!(event, StreamEvent::Warning { code, .. } if code == want)
}

#[tokio::test]
async fn interaction_queue_after_lingering_run_headless_binds_in_stream() {
    // The CLI exits, but a background child keeps stdout open: `run` cannot
    // return until it ends. The id must already be bound by then.
    let dir = tempfile::tempdir().unwrap();
    let result = format!(
        r#"echo '{{"type":"result","subtype":"success","result":"ok","session_id":"{ID}","cost_usd":0.01}}'"#
    );
    let binary = stub(
        dir.path(),
        &format!("{}\n{result}\nsleep 3 &\n", init_line()),
    );
    let (tx, mut rx) = mpsc::unbounded_channel();
    let run = tokio::spawn(async move {
        super::headless::run(&binary, "claude", request(), tx, CancellationToken::new()).await
    });

    let events = events_until_completed(&mut rx).await;
    let bound = events
        .iter()
        .position(|e| matches!(e, StreamEvent::Warning { code, message } if code == SESSION_BOUND_CODE && message == ID))
        .expect("id bound in-stream");
    assert!(
        bound < events.len() - 1,
        "bound before Completed: {events:?}"
    );
    assert!(
        !run.is_finished(),
        "run is still held by the lingering child"
    );
    assert!(!events.iter().any(|e| is_code(e, TURN_NO_RESULT_CODE)));
    run.abort();
}

#[tokio::test]
async fn interaction_queue_kept_after_crash_headless_marks_no_result() {
    let dir = tempfile::tempdir().unwrap();
    let binary = stub(dir.path(), &format!("{}\nexit 1\n", init_line()));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let run = tokio::spawn(async move {
        super::headless::run(&binary, "claude", request(), tx, CancellationToken::new()).await
    });

    let events = events_until_completed(&mut rx).await;
    let n = events.len();
    assert!(
        n >= 2 && is_code(&events[n - 2], TURN_NO_RESULT_CODE),
        "the synthetic Completed is marked: {events:?}"
    );
    let _ = run.await;
}
