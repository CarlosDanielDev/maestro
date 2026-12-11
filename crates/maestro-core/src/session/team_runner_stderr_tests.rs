//! #1754: a team-run session whose agent prints to stderr after its
//! successful result must settle completed, pass its gates and not retry.
//! Child of `team_runner_tests` so it reuses `FakeLauncher`.

#![cfg(unix)]

use super::*;
use crate::agent_provider::claude::ClaudeProvider;
use crate::agent_provider::types::{AgentProvider, AgentProviderEvent, AgentRequest};
use crate::session::manager::ManagedSession;
use crate::session::retry::RetryPolicy;
use crate::session::transition::TransitionReason;
use crate::session::types::Session;
use crate::work::run_ledger::RunLedger;
use std::os::unix::fs::PermissionsExt;

/// A `claude` stub: a successful result line, then a stderr line, exit 0.
fn stub(dir: &std::path::Path) -> String {
    let script = dir.join("stub-1754.sh");
    let body = r#"#!/bin/sh
echo '{"type":"result","subtype":"success","result":"3 tests OK","session_id":"s-1754","cost_usd":0.01}'
echo '[claude-code:unrecognized_model] {"model":"glm-4.5-air"}' >&2
"#;
    std::fs::write(&script, body).expect("write stub");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    script.to_string_lossy().into_owned()
}

/// Run the stub through the real provider and feed its events to a gated
/// session, then pass the gates the way the completion pipeline does.
async fn session_after_run(dir: &std::path::Path) -> Session {
    let provider = ClaudeProvider::new(stub(dir));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut request = AgentRequest::stream_json("fix #19".into(), "haiku".into());
    request.permission_mode = Some("acceptEdits".to_string());
    let _ = provider.run(request, tx, CancellationToken::new()).await;

    let mut session = Session::new(
        "fix #19".into(),
        "haiku".into(),
        "team".into(),
        Some(19),
        None,
    );
    session.status = SessionStatus::Running;
    session.gates_pending = true;
    let mut managed = ManagedSession::with_worktree(
        session,
        Some(dir.into()),
        Some("maestro/issue-19".into()),
        None,
    );
    while let Ok(event) = rx.try_recv() {
        if let AgentProviderEvent::Stream(event) = event {
            managed.handle_event(&event);
        }
    }
    if managed.session.status == SessionStatus::GatesRunning {
        let _ = managed
            .session
            .transition_to(SessionStatus::Completed, TransitionReason::GatesPassed);
    }
    managed.session
}

fn one_issue_scheduler() -> Scheduler {
    let mut metas = HashMap::new();
    metas.insert(19, meta(19, Some(1), vec![]));
    Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![19],
        },
        metas,
        1,
    )
    .expect("scheduler build")
}

#[tokio::test]
async fn team_run_completed_gates_passed_no_retry() {
    let dir = tempfile::tempdir().expect("tempdir");
    let session = session_after_run(dir.path()).await;
    assert_eq!(
        session.status,
        SessionStatus::Completed,
        "session: {:?}",
        session.activity_log
    );
    let policy = RetryPolicy::new(2, 0, crate::config::HollowRetryConfig::default());
    assert!(
        !policy.should_retry(&session),
        "a completed session starts no retry"
    );

    let feed = HashMap::from([(19, (session.status, session.is_hollow_completion))]);
    let (_tx, rx) = watch::channel(feed);
    let launcher = Arc::new(
        FakeLauncher::new()
            .with_gate_result(19, true)
            .with_statuses(rx),
    );
    let path = dir.path().join("run.jsonl");
    let outcome = run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        one_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;

    assert_eq!(outcome.succeeded, vec![19]);
    let text = std::fs::read_to_string(&path).expect("ledger file");
    assert!(text.contains(r#""outcome":"success""#), "ledger: {text}");
    assert!(
        text.contains(r#""event":"gates","issue":19,"passed":true"#),
        "ledger: {text}"
    );
    let last: serde_json::Value =
        serde_json::from_str(text.lines().last().expect("run_end")).expect("json");
    assert_eq!(last["event"], "run_end", "ledger: {text}");
    assert_eq!(last["succeeded"], 1, "ledger: {text}");
    assert_eq!(last["failed"], 0, "ledger: {text}");
}
