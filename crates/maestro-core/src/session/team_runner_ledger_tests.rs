//! #1370 run ledger tests. Child of `team_runner_tests` so they reuse
//! `FakeLauncher` and the scheduler helpers.

use super::*;
use crate::session::team_runner::ledger::settle_pr;
use crate::work::run_ledger::{LedgerEvent, Outcome, RunLedger, to_line};
use std::collections::HashMap;

/// Read every JSON line of a ledger file, keeping the `event` names in order.
fn event_names(path: &std::path::Path) -> Vec<String> {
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
            session: None,
        },
        LedgerEvent::Gates {
            issue: 10,
            passed: true,
        },
        LedgerEvent::Pr {
            issue: 10,
            pr_number: 100,
        },
        LedgerEvent::RunEnd {
            succeeded: 1,
            failed: 0,
            skipped: 0,
            cost_usd: 0.0,
            duration_ms: 0,
            sessions: Vec::new(),
        },
    ];
    for event in &events {
        match event {
            LedgerEvent::Plan { .. }
            | LedgerEvent::Launch { .. }
            | LedgerEvent::SessionTerminal { .. }
            | LedgerEvent::Gates { .. }
            | LedgerEvent::Pr { .. }
            | LedgerEvent::RunEnd { .. } => {}
        }
        let line = to_line(event, 1).expect("serialize");
        let v: serde_json::Value = serde_json::from_str(&line).expect("json");
        for key in v.as_object().expect("object").keys() {
            assert!(allowed.contains(&key.as_str()), "unexpected field {key}");
        }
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

fn one_issue_scheduler() -> Scheduler {
    let mut metas = HashMap::new();
    metas.insert(10, meta(10, Some(1), vec![]));
    Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![10],
        },
        metas,
        1,
    )
    .expect("scheduler build")
}

/// The live order: the verdict resolves first, the PR is recorded later and
/// only then does the PR step settle. `pr` is the number set by that step.
struct LiveOrderLauncher {
    pr: Mutex<Option<u64>>,
    settled: watch::Sender<bool>,
}

impl LiveOrderLauncher {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            pr: Mutex::new(None),
            settled: watch::channel(false).0,
        })
    }

    fn settle(&self, pr: Option<u64>) {
        *self.pr.lock().unwrap() = pr;
        self.settled.send_replace(true);
    }
}

#[async_trait]
impl TeamLauncher for LiveOrderLauncher {
    async fn spawn_for_issue(&self, _: IssueNumber, _: String) -> Result<Uuid, String> {
        Ok(Uuid::nil())
    }

    async fn wait_until_terminal(&self, _: IssueNumber) -> Result<(), String> {
        Ok(())
    }

    async fn wait_for_pr_settled(&self, _: IssueNumber) {
        let _ = self.settled.subscribe().wait_for(|done| *done).await;
    }

    fn session_facts(&self, _: IssueNumber) -> Option<SessionFacts> {
        Some(SessionFacts {
            id: Uuid::nil(),
            model: "m".into(),
            branch: Some("maestro/issue-10".into()),
            cost_usd: 0.0,
            gates: None,
            pr_number: *self.pr.lock().unwrap(),
        })
    }
}

async fn run_live(launcher: &Arc<LiveOrderLauncher>, path: &std::path::Path) -> String {
    run_team_recorded(
        Arc::clone(launcher) as Arc<dyn TeamLauncher>,
        one_issue_scheduler(),
        "app-default".to_string(),
        CancellationToken::new(),
        RunLedger::new(path.to_path_buf()),
    )
    .await;
    std::fs::read_to_string(path).expect("ledger file")
}

#[tokio::test]
async fn run_ledger_pr_recorded_after_verdict() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    let launcher = LiveOrderLauncher::new();
    let late = Arc::clone(&launcher);
    tokio::spawn(async move {
        sleep(Duration::from_millis(50)).await;
        late.settle(Some(100));
    });
    let text = run_live(&launcher, &path).await;
    assert_eq!(
        event_names(&path),
        ["plan", "launch", "session_terminal", "pr", "run_end"],
        "ledger: {text}"
    );
    assert!(text.contains(r#""pr_number":100"#), "ledger: {text}");
    assert!(text.contains("maestro/issue-10"), "ledger: {text}");
}

#[tokio::test]
async fn run_ledger_no_pr_settles_without_hanging() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("run.jsonl");
    let launcher = LiveOrderLauncher::new();
    let late = Arc::clone(&launcher);
    tokio::spawn(async move {
        sleep(Duration::from_millis(20)).await;
        late.settle(None);
    });
    let text = tokio::time::timeout(Duration::from_secs(5), run_live(&launcher, &path))
        .await
        .expect("runner hung on a session with no PR");
    assert_eq!(
        event_names(&path),
        ["plan", "launch", "session_terminal", "run_end"],
        "ledger: {text}"
    );
}

#[tokio::test]
async fn run_ledger_missing_pr_signal_times_out() {
    let launcher = LiveOrderLauncher::new();
    let waited = settle_pr(&*launcher, 10, Duration::from_millis(30)).await;
    assert!(!waited, "a missing signal must report a timeout");
    launcher.settle(None);
    assert!(settle_pr(&*launcher, 10, Duration::from_millis(30)).await);
}
