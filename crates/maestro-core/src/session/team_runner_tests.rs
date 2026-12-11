//! Tests for `session::team_runner` (#881). Lives in a sibling file so
//! the main runner stays under the 400-line cap (`scripts/check-file-size.sh`).
//! Wired in via `#[cfg(test)] #[path = "team_runner_tests.rs"] mod tests;`.

use super::*;
use crate::orchestration::dag::{IssueMeta, IssueState};
use crate::orchestration::team::ResolvedTeam;
use crate::orchestration::team::{RoleBinding, SourceTier};
use crate::orchestration::types::{Primitive, TeamInput, TeamRole};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use tokio::sync::watch;
use tokio::time::{Duration, sleep};

/// Per-issue `(status, hollow)` the fake's sessions report.
type StatusFeed = HashMap<IssueNumber, (SessionStatus, bool)>;

/// Records every spawn call. Optionally fails specific issue numbers
/// and adds a per-spawn delay so concurrency assertions are observable.
struct FakeLauncher {
    calls: Mutex<Vec<(IssueNumber, String, Instant)>>,
    fail_issues: HashMap<IssueNumber, String>,
    delay_ms: u64,
    /// `None`: every session finishes the moment it spawns.
    statuses: Option<watch::Receiver<StatusFeed>>,
    waves: Mutex<Vec<usize>>,
    /// Issues whose session ran gates, and whether they passed.
    gate_results: HashMap<IssueNumber, bool>,
    /// PR number the session of each issue opened (#1370).
    prs: HashMap<IssueNumber, u64>,
    /// Model, branch and cost of each issue's session (#1370).
    sessions: HashMap<IssueNumber, (String, Option<String>, f64)>,
    /// PRs the runner announced through `pr_recorded` (#1612).
    recorded_prs: Mutex<Vec<u64>>,
    /// Ledger file to break (swap for a directory) once a PR is announced,
    /// so every later write fails (#1637).
    break_ledger_on_pr: Option<std::path::PathBuf>,
    /// How often the runner reported its ledger off (#1637).
    ledger_offs: Mutex<usize>,
}

impl FakeLauncher {
    fn new() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            fail_issues: HashMap::new(),
            delay_ms: 0,
            statuses: None,
            waves: Mutex::new(Vec::new()),
            gate_results: HashMap::new(),
            prs: HashMap::new(),
            sessions: HashMap::new(),
            recorded_prs: Mutex::new(Vec::new()),
            break_ledger_on_pr: None,
            ledger_offs: Mutex::new(0),
        }
    }

    fn with_pr(mut self, issue: IssueNumber, pr_number: u64) -> Self {
        self.prs.insert(issue, pr_number);
        self
    }

    fn with_session(mut self, issue: IssueNumber, model: &str, branch: &str, cost: f64) -> Self {
        self.sessions
            .insert(issue, (model.into(), Some(branch.into()), cost));
        self
    }

    fn with_gate_result(mut self, issue: IssueNumber, passed: bool) -> Self {
        self.gate_results.insert(issue, passed);
        self
    }

    fn with_statuses(mut self, rx: watch::Receiver<StatusFeed>) -> Self {
        self.statuses = Some(rx);
        self
    }

    fn spawned(&self) -> Vec<IssueNumber> {
        self.calls()
            .into_iter()
            .map(|(issue, _, _)| issue)
            .collect()
    }

    fn with_failure(mut self, issue: IssueNumber, reason: &str) -> Self {
        self.fail_issues.insert(issue, reason.to_string());
        self
    }

    fn with_delay_ms(mut self, ms: u64) -> Self {
        self.delay_ms = ms;
        self
    }

    fn calls(&self) -> Vec<(IssueNumber, String, Instant)> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl TeamLauncher for FakeLauncher {
    async fn spawn_for_issue(&self, issue: IssueNumber, agent_id: String) -> Result<Uuid, String> {
        let recorded_at = Instant::now();
        self.calls
            .lock()
            .unwrap()
            .push((issue, agent_id, recorded_at));
        if self.delay_ms > 0 {
            sleep(Duration::from_millis(self.delay_ms)).await;
        }
        if let Some(reason) = self.fail_issues.get(&issue) {
            return Err(reason.clone());
        }
        Ok(Uuid::new_v4())
    }

    async fn wait_until_terminal(&self, issue: IssueNumber) -> Result<(), String> {
        let Some(rx) = self.statuses.clone() else {
            return Ok(());
        };
        wait_for_verdict(rx, |feed| {
            feed.get(&issue)
                .and_then(|&(status, hollow)| team_verdict(status, hollow))
        })
        .await
    }

    fn wave_started(&self, wave: usize) {
        self.waves.lock().unwrap().push(wave);
    }

    fn session_facts(&self, issue: IssueNumber) -> Option<SessionFacts> {
        let (model, branch, cost_usd) =
            self.sessions
                .get(&issue)
                .cloned()
                .unwrap_or(("fake-model".into(), None, 0.0));
        Some(SessionFacts {
            id: Uuid::from_u128(u128::from(issue)),
            model,
            branch,
            cost_usd,
            gates: self.gate_results.get(&issue).copied(),
            pr_number: self.prs.get(&issue).copied(),
        })
    }

    fn pr_recorded(&self, pr_number: u64) {
        self.recorded_prs.lock().unwrap().push(pr_number);
        if let Some(path) = &self.break_ledger_on_pr {
            std::fs::remove_file(path).unwrap();
            std::fs::create_dir(path).unwrap();
        }
    }

    fn ledger_off(&self) {
        *self.ledger_offs.lock().unwrap() += 1;
    }
}

fn pipeline_team(implementer: &str, reviewer: &str) -> ResolvedTeam {
    let mut bindings = HashMap::new();
    bindings.insert(
        TeamRole::Implementer,
        RoleBinding {
            agent: implementer.into(),
            mode: None,
            model_override: None,
            prompt_addendum: None,
            fallback_agent: None,
        },
    );
    bindings.insert(
        TeamRole::Reviewer,
        RoleBinding {
            agent: reviewer.into(),
            mode: None,
            model_override: None,
            prompt_addendum: None,
            fallback_agent: None,
        },
    );
    bindings.insert(
        TeamRole::Docs,
        RoleBinding {
            agent: implementer.into(),
            mode: None,
            model_override: None,
            prompt_addendum: None,
            fallback_agent: None,
        },
    );
    ResolvedTeam {
        name: "mixed-pipeline".into(),
        primitive: Primitive::Pipeline,
        min_agents: vec![implementer.into(), reviewer.into()],
        bindings,
        source_tier: SourceTier::Project,
    }
}

fn meta(n: IssueNumber, ms: Option<u64>, blocked_by: Vec<IssueNumber>) -> IssueMeta {
    IssueMeta {
        number: n,
        state: IssueState::Open,
        milestone: ms,
        blocked_by,
    }
}

/// 2-level scheduler: L0 = [10], L1 = [11, 12].
fn two_level_scheduler(max_parallel: usize) -> Scheduler {
    let mut metas = HashMap::new();
    metas.insert(10, meta(10, Some(1), vec![]));
    metas.insert(11, meta(11, Some(1), vec![10]));
    metas.insert(12, meta(12, Some(1), vec![10]));
    Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![10, 11, 12],
        },
        metas,
        max_parallel,
    )
    .expect("scheduler build")
}

#[tokio::test]
async fn run_team_drains_level_before_next() {
    let scheduler = two_level_scheduler(3);
    let launcher = Arc::new(FakeLauncher::new().with_delay_ms(10));
    let outcome = run_team(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        scheduler,
        "app-default".to_string(),
    )
    .await;
    assert_eq!(outcome.succeeded.len(), 3);
    assert!(outcome.failed.is_empty());
    assert!(outcome.skipped_due_to_upstream.is_empty());

    let calls = launcher.calls();
    let l0_at = calls
        .iter()
        .find(|(issue, _, _)| *issue == 10)
        .map(|(_, _, t)| *t)
        .expect("L0 spawn missing");
    for (issue, _, t) in &calls {
        if *issue == 10 {
            continue;
        }
        assert!(
            *t >= l0_at + Duration::from_millis(9),
            "L1 issue {issue} spawn at {:?} should not start before L0 spawn delay completes (l0_at={:?})",
            t,
            l0_at,
        );
    }
    assert!(outcome.into_apply_result().is_ok());
}

#[tokio::test]
async fn run_team_partial_failure_names_issue() {
    let scheduler = two_level_scheduler(3);
    let launcher = Arc::new(FakeLauncher::new().with_failure(11, "simulated spawn error"));
    let outcome = run_team(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        scheduler,
        "app-default".to_string(),
    )
    .await;
    assert!(outcome.succeeded.contains(&10));
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].issue, 11);
    assert_eq!(outcome.failed[0].reason, "simulated spawn error");
    assert!(outcome.skipped_due_to_upstream.is_empty());

    let summary = outcome.into_apply_result();
    let err = summary.expect_err("partial-failure should produce Err");
    assert_eq!(err, "Issue #11 failed: simulated spawn error");
}

#[tokio::test]
async fn run_team_skips_downstream_levels_on_failure() {
    let mut metas = HashMap::new();
    metas.insert(10, meta(10, Some(1), vec![]));
    metas.insert(11, meta(11, Some(1), vec![10]));
    metas.insert(12, meta(12, Some(1), vec![11]));
    let scheduler = Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![10, 11, 12],
        },
        metas,
        3,
    )
    .expect("scheduler build");
    let launcher = Arc::new(FakeLauncher::new().with_failure(11, "fail at L1"));
    let outcome = run_team(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        scheduler,
        "app-default".to_string(),
    )
    .await;
    assert_eq!(outcome.succeeded, vec![10]);
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].issue, 11);
    assert_eq!(outcome.skipped_due_to_upstream, vec![12]);
}

#[tokio::test]
async fn run_team_caps_concurrency_at_max_parallel() {
    // 5 issues at L0, max_parallel = 2, delay 30ms per spawn.
    // With cap=2 wall-clock should be ≥ ceil(5/2) * 30 = 90ms.
    let mut metas = HashMap::new();
    for n in 10..=14 {
        metas.insert(n, meta(n, Some(1), vec![]));
    }
    let scheduler = Scheduler::from_input(
        pipeline_team("claude", "qwen"),
        TeamInput::IssueSet {
            primary_milestone: Some(1),
            issues: vec![10, 11, 12, 13, 14],
        },
        metas,
        2,
    )
    .expect("scheduler build");
    let launcher = Arc::new(FakeLauncher::new().with_delay_ms(30));
    let started = Instant::now();
    let _ = run_team(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        scheduler,
        "app-default".to_string(),
    )
    .await;
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(80),
        "expected ≥80ms with semaphore cap, got {elapsed:?}",
    );
}

#[tokio::test]
async fn run_team_passes_implementer_binding_as_agent_id() {
    let scheduler = two_level_scheduler(3);
    let launcher = Arc::new(FakeLauncher::new());
    let _ = run_team(
        Arc::clone(&launcher) as Arc<dyn TeamLauncher>,
        scheduler,
        "app-default".to_string(),
    )
    .await;
    let calls = launcher.calls();
    for (_, agent_id, _) in &calls {
        assert_eq!(
            agent_id, "claude",
            "L2 session must use Implementer binding"
        );
    }
}

// #1246 wave-gating tests live in a child module to keep this file under
// the 400-line cap; they reuse `FakeLauncher` and the scheduler helpers.
#[path = "team_runner_wave_tests.rs"]
mod waves;

#[path = "team_runner_ledger_tests.rs"]
mod ledger;

#[path = "team_runner_ledger_live_tests.rs"]
mod ledger_live;

#[path = "team_runner_stderr_tests.rs"]
mod stderr;
