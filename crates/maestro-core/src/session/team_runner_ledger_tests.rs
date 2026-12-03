//! #1370 run ledger tests. Child of `team_runner_tests` so they reuse
//! `FakeLauncher` and the scheduler helpers.

use super::*;
use crate::work::run_ledger::{
    LedgerEvent, LedgerSession, MergeResult, Outcome, RunLedger, to_line,
};
use std::collections::HashMap;

/// Read every JSON line of a ledger file, keeping the `event` names in order.
pub(super) fn event_names(path: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .expect("ledger file")
        .lines()
        .map(|line| {
            let v: serde_json::Value = serde_json::from_str(line).expect("json line");
            v["event"].as_str().expect("event name").to_string()
        })
        .collect()
}

/// Two issues in two waves: L0 = [10], L1 = [11] (11 is blocked by 10).
fn two_issue_scheduler() -> Scheduler {
    let mut metas = HashMap::new();
    metas.insert(10, meta(10, Some(1), vec![]));
    metas.insert(11, meta(11, Some(1), vec![10]));
    Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![10, 11],
        },
        metas,
        2,
    )
    .expect("scheduler build")
}

#[tokio::test]
async fn run_ledger_writes_stage_order() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    let launcher = Arc::new(
        FakeLauncher::new()
            .with_gate_result(10, true)
            .with_gate_result(11, true)
            .with_pr(10, 100)
            .with_pr(11, 101),
    );
    let outcome = run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;
    assert_eq!(outcome.succeeded.len(), 2);
    assert_eq!(
        event_names(&path),
        [
            "plan",
            "launch",
            "session_terminal",
            "gates",
            "pr",
            "launch",
            "session_terminal",
            "gates",
            "pr",
            "run_end",
        ]
    );
}

#[tokio::test]
async fn run_ledger_hollow_not_success() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    // Issue 10 completes hollow; the run stops there, so 11 never spawns.
    let feed: StatusFeed = [(10, (SessionStatus::Completed, true))].into();
    let (_tx, rx) = watch::channel(feed);
    let launcher = Arc::new(FakeLauncher::new().with_statuses(rx));
    run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;
    let text = std::fs::read_to_string(&path).expect("ledger file");
    assert!(text.contains(r#""outcome":"hollow""#), "ledger: {text}");
    assert!(!text.contains(r#""outcome":"success""#), "ledger: {text}");
    assert!(!text.contains(r#""gates""#), "hollow has no gate result");
}

#[test]
fn run_ledger_no_sensitive_fields() {
    let allowed = [
        "ts",
        "event",
        "waves",
        "issue",
        "agent_id",
        "outcome",
        "session",
        "passed",
        "pr_number",
        "succeeded",
        "failed",
        "skipped",
        "cost_usd",
        "duration_ms",
        "sessions",
        "result",
    ];
    // Exhaustive match: a new variant will not compile until it is listed here.
    let events = [
        LedgerEvent::Plan {
            waves: vec![vec![10]],
        },
        LedgerEvent::Launch {
            issue: 10,
            agent_id: "claude".into(),
        },
        LedgerEvent::SessionTerminal {
            issue: 10,
            outcome: Outcome::Hollow,
            session: Some(ledger_session()),
        },
        LedgerEvent::Gates {
            issue: 10,
            passed: true,
        },
        LedgerEvent::Pr {
            issue: 10,
            pr_number: 100,
        },
        LedgerEvent::Merge {
            pr_number: 100,
            result: MergeResult::Failed,
        },
        LedgerEvent::RunEnd {
            succeeded: 1,
            failed: 0,
            skipped: 0,
            cost_usd: 0.0,
            duration_ms: 0,
            sessions: vec![ledger_session()],
        },
    ];
    for event in &events {
        match event {
            LedgerEvent::Plan { .. }
            | LedgerEvent::Launch { .. }
            | LedgerEvent::SessionTerminal { .. }
            | LedgerEvent::Gates { .. }
            | LedgerEvent::Pr { .. }
            | LedgerEvent::Merge { .. }
            | LedgerEvent::RunEnd { .. } => {}
        }
        let line = to_line(event, 1).expect("serialize");
        let v: serde_json::Value = serde_json::from_str(&line).expect("json");
        assert_keys_allowed(&v, &allowed, &["id", "model", "branch"], true);
    }
}

fn ledger_session() -> LedgerSession {
    LedgerSession {
        id: "s".into(),
        model: "m".into(),
        branch: Some("b".into()),
    }
}

/// Walk every key at every depth. The event object takes `top`; the nested
/// session objects (`session`, `sessions[]`) take exactly `session_keys`;
/// no other object may appear.
fn assert_keys_allowed(v: &serde_json::Value, top: &[&str], session_keys: &[&str], is_event: bool) {
    match v {
        serde_json::Value::Object(map) => {
            let allowed = if is_event { top } else { session_keys };
            for (key, child) in map {
                assert!(allowed.contains(&key.as_str()), "unexpected field {key}");
                if is_event && (key == "session" || key == "sessions") {
                    let items = child
                        .as_array()
                        .map_or_else(|| vec![child], |a| a.iter().collect());
                    for item in items {
                        if item.is_object() {
                            assert_keys_allowed(item, top, session_keys, false);
                        }
                    }
                } else {
                    assert_no_objects(child, key);
                }
            }
        }
        _ => unreachable!("ledger lines are objects"),
    }
}

fn assert_no_objects(v: &serde_json::Value, key: &str) {
    match v {
        serde_json::Value::Object(_) => panic!("unexpected nested object under {key}"),
        serde_json::Value::Array(items) => items.iter().for_each(|i| assert_no_objects(i, key)),
        _ => {}
    }
}

#[tokio::test]
async fn run_ledger_io_error_is_not_fatal() {
    let dir = tempfile::tempdir().expect("tempdir");
    // A regular file where a directory is needed: every write fails.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "not a dir").expect("blocker file");
    let path = blocker.join("sub").join("run.jsonl");
    let ledger = RunLedger::new(path);
    let launcher = Arc::new(FakeLauncher::new());
    let outcome = run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        ledger,
    )
    .await;
    assert_eq!(outcome.succeeded, vec![10, 11]);
    assert!(outcome.failed.is_empty());
    assert!(outcome.into_apply_result().is_ok());
}

#[tokio::test]
async fn run_ledger_gates_only_when_gates_ran() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    // Issue 10 ran gates and passed; issue 11 completed with no gates configured.
    let launcher = Arc::new(FakeLauncher::new().with_gate_result(10, true));
    let outcome = run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;
    assert_eq!(outcome.succeeded, vec![10, 11]);
    let text = std::fs::read_to_string(&path).expect("ledger file");
    let gates: Vec<&str> = text
        .lines()
        .filter(|l| l.contains(r#""event":"gates""#))
        .collect();
    assert_eq!(gates.len(), 1, "ledger: {text}");
    assert!(gates[0].contains(r#""issue":10"#), "ledger: {text}");
    assert!(
        !gates.iter().any(|g| g.contains(r#""issue":11"#)),
        "ungated issue must not get a gate pass: {text}"
    );
}

#[tokio::test]
async fn run_ledger_run_end_has_run_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    let launcher = Arc::new(
        FakeLauncher::new()
            .with_session(10, "claude-opus", "maestro/issue-10", 0.25)
            .with_session(11, "claude-sonnet", "maestro/issue-11", 0.75),
    );
    run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;
    let text = std::fs::read_to_string(&path).expect("ledger file");
    let last = text.lines().last().expect("run_end line");
    let v: serde_json::Value = serde_json::from_str(last).expect("json");
    assert_eq!(v["event"], "run_end", "ledger: {text}");
    assert_eq!(v["cost_usd"], 1.0, "ledger: {text}");
    assert!(v["duration_ms"].is_u64(), "ledger: {text}");
    let sessions = v["sessions"].as_array().expect("sessions array");
    assert_eq!(sessions.len(), 2, "ledger: {text}");
    for session in sessions {
        assert!(session["id"].is_string(), "ledger: {text}");
        assert!(session["model"].is_string(), "ledger: {text}");
        assert!(session["branch"].is_string(), "ledger: {text}");
    }
    assert_eq!(sessions[0]["model"], "claude-opus", "ledger: {text}");
    assert_eq!(sessions[1]["branch"], "maestro/issue-11", "ledger: {text}");
}

#[tokio::test]
async fn run_ledger_pr_only_when_pr_opened() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    // Only issue 10 opened a PR; issue 11 finished with no PR.
    let launcher = Arc::new(FakeLauncher::new().with_pr(10, 100));
    run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.clone()),
    )
    .await;
    let text = std::fs::read_to_string(&path).expect("ledger file");
    let prs: Vec<&str> = text
        .lines()
        .filter(|l| l.contains(r#""event":"pr""#))
        .collect();
    assert_eq!(prs.len(), 1, "ledger: {text}");
    assert!(prs[0].contains(r#""issue":10"#), "ledger: {text}");
}

/// #1612: the UI learns a PR's ledger only once its `pr` line is written,
/// and never from a ledger that is off.
#[tokio::test]
async fn run_ledger_announces_only_written_prs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "not a dir").expect("blocker file");
    let cases = [
        (RunLedger::new(dir.path().join("run.jsonl")), vec![100]),
        (RunLedger::disabled(), vec![]),
        (RunLedger::new(blocker.join("run.jsonl")), vec![]),
    ];
    for (ledger, expected) in cases {
        let launcher = Arc::new(FakeLauncher::new().with_pr(10, 100));
        run_team_recorded(
            Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
            two_issue_scheduler(),
            "app-default".to_string(),
            CancellationToken::new(),
            ledger,
        )
        .await;
        assert_eq!(*launcher.recorded_prs.lock().unwrap(), expected);
    }
}

/// #1637: once the ledger turns off after a `pr` line (here every write
/// after the first PR fails), the runner tells the launcher right away, so the UI
/// drops that PR's ledger and writes no `merge` line into it.
#[tokio::test]
async fn run_ledger_off_after_pr_is_reported() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    let mut launcher = FakeLauncher::new().with_pr(10, 100);
    launcher.break_ledger_on_pr = Some(path.clone());
    let launcher = Arc::new(launcher);
    run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path),
    )
    .await;
    assert_eq!(*launcher.recorded_prs.lock().unwrap(), [100]);
    // Two reports: one from issue 11's task (its `launch` write fails),
    // before `run_end`, since a PR can merge mid-run; one after `run_end`.
    assert_eq!(
        *launcher.ledger_offs.lock().unwrap(),
        2,
        "ledger off must be reported in the task and after run_end"
    );
}

/// #1637: a ledger that stays on is never reported off.
#[tokio::test]
async fn run_ledger_on_is_not_reported_off() {
    let dir = tempfile::tempdir().expect("tempdir");
    let launcher = Arc::new(FakeLauncher::new().with_pr(10, 100));
    run_team_recorded(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        two_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(dir.path().join("run.jsonl")),
    )
    .await;
    assert_eq!(*launcher.ledger_offs.lock().unwrap(), 0);
}
