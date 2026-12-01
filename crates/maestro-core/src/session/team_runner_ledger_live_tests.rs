//! #1370 run ledger tests for the live order: the verdict resolves first,
//! the PR step settles later. Child of `team_runner_tests`.

use super::ledger::event_names;
use super::*;
use crate::session::team_runner::ledger::settle_pr;
use crate::work::run_ledger::RunLedger;
use std::collections::HashMap;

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
