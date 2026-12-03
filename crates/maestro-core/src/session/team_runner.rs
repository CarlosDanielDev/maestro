#![allow(dead_code)]

//! Level-by-level team runner for L2 dispatch (#881).
//!
//! `run_team` walks a `Scheduler`'s level DAG, spawning one session per
//! planned issue via a `TeamLauncher` trait. Per-level concurrency is
//! bounded by `Scheduler.max_parallel`. A level starts only when every
//! session of the previous level is terminal (#1246). A level-internal
//! failure (spawn error, or a session that ends killed, errored, hollow or
//! with failed gates) short-circuits the run and the downstream levels are
//! marked `skipped_due_to_upstream`.
//!
//! Replaces the placeholder fan-out in `screen_dispatch.rs::LaunchTeam`
//! that flattened every level into a single `LaunchSessions` push. See
//! `architect-blueprint.md` (R1) for the L2-vs-L1 scope decision: the
//! per-issue session here uses the team's Implementer binding; true L1
//! sub-agent routing remains a follow-up.

use crate::orchestration::scheduler::Scheduler;
use crate::session::types::SessionStatus;
use crate::state::types::IssueNumber;
use crate::work::run_ledger::{LedgerEvent, RunLedger};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{Semaphore, watch};
pub use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[path = "team_runner_ledger.rs"]
mod ledger;
use ledger::{PR_SETTLE_TIMEOUT, push_finished, record, record_finish, report_off, settle_pr};
pub use ledger::{SessionFacts, record_terminal};

#[async_trait]
pub trait TeamLauncher: Send + Sync {
    async fn spawn_for_issue(&self, issue: IssueNumber, agent_id: String) -> Result<Uuid, String>;

    /// Resolve once the session spawned for `issue` is terminal (#1246).
    /// `Ok` only for a clean finish; `Err` carries the failure reason.
    async fn wait_until_terminal(&self, issue: IssueNumber) -> Result<(), String>;

    /// Called when wave `wave` (0-based) starts spawning, so a UI can show
    /// which waves are still waiting.
    fn wave_started(&self, _wave: usize) {}

    /// Resolve once the PR step of `issue`'s session has settled: a PR was
    /// recorded, or none will be made (#1370). The PR comes after the
    /// verdict, so the runner waits here before it reads the facts.
    async fn wait_for_pr_settled(&self, _issue: IssueNumber) {}

    /// Facts of the session that ended `issue` (#1370). Read after
    /// `wait_until_terminal`.
    fn session_facts(&self, _issue: IssueNumber) -> Option<SessionFacts> {
        None
    }

    /// Called once the ledger holds a `pr` line for `pr_number` and is
    /// still on, so the UI can append that PR's `merge` to the same ledger
    /// later (#1612).
    fn pr_recorded(&self, _pr_number: u64) {}

    /// Called when the run's ledger is off, so the UI writes no later
    /// line (a PR's `merge`) into its file (#1637). May come more than once.
    fn ledger_off(&self) {}
}

/// Failure reasons the verdict reports. The run ledger matches on these
/// (#1370), so they live in one place.
pub const HOLLOW_REASON: &str = "session ended hollow (no real work)";
pub const FAILED_GATES_REASON: &str = "session failed its gates";

/// What a session's status means for the team gate (#1246). `None` while
/// the session can still move (Paused and Stalled included), so the next
/// wave keeps waiting. A hollow completion counts as a failure.
pub fn team_verdict(status: SessionStatus, hollow: bool) -> Option<Result<(), String>> {
    use SessionStatus::*;
    match status {
        Completed if hollow => Some(Err(HOLLOW_REASON.to_string())),
        Completed | NeedsReview => Some(Ok(())),
        Killed => Some(Err("session was killed".to_string())),
        FailedGates => Some(Err(FAILED_GATES_REASON.to_string())),
        // A retry moves the session to Retrying before the feed sees it,
        // so an Errored session here has no retry left.
        Errored => Some(Err("session errored".to_string())),
        Queued | Spawning | Running | GatesRunning | Paused | Stalled | Retrying | CiFix
        | NeedsPr | ConflictFix | Interactive => None,
    }
}

/// Wait on a status feed until `verdict` decides. A closed feed is a
/// failure: nobody can report the session's end any more.
pub async fn wait_for_verdict<T>(
    mut rx: watch::Receiver<T>,
    mut verdict: impl FnMut(&T) -> Option<Result<(), String>>,
) -> Result<(), String> {
    let mut decided = None;
    let waited = rx
        .wait_for(|value| {
            decided = verdict(value);
            decided.is_some()
        })
        .await;
    match (waited, decided) {
        (Ok(_), Some(result)) => result,
        _ => Err("session feed closed before the session finished".to_string()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueFailure {
    pub issue: IssueNumber,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct TeamOutcome {
    pub team_name: String,
    pub succeeded: Vec<IssueNumber>,
    pub failed: Vec<IssueFailure>,
    pub skipped_due_to_upstream: Vec<IssueNumber>,
    /// Why the downstream waves were skipped, e.g. `wave 1 failed: #10 ...`.
    pub skip_reason: Option<String>,
}

impl TeamOutcome {
    pub fn new(team_name: String) -> Self {
        Self {
            team_name,
            succeeded: Vec::new(),
            failed: Vec::new(),
            skipped_due_to_upstream: Vec::new(),
            skip_reason: None,
        }
    }

    /// Collapse the outcome into the `Result<(), String>` shape the
    /// wizard's `apply_launch_result` consumes. Ok iff no failures and
    /// no upstream-skipped issues; Err names the first failing issue.
    pub fn into_apply_result(self) -> Result<(), String> {
        let skipped = self.skipped_due_to_upstream.len();
        // #1246: a failed or cancelled wave names itself in the banner.
        if let Some(reason) = self.skip_reason
            && (skipped > 0 || self.failed.is_empty())
        {
            return Err(match skipped {
                0 => reason,
                n => format!("{reason}; {n} downstream issue(s) skipped"),
            });
        }
        if let Some(first) = self.failed.first() {
            return Err(format!("Issue #{} failed: {}", first.issue, first.reason));
        }
        if skipped > 0 {
            return Err(format!(
                "{skipped} downstream issue(s) skipped after upstream failure"
            ));
        }
        Ok(())
    }
}

/// Walk `scheduler.levels()` level-by-level, spawning one session per
/// issue via `launcher` with the team's resolved `agent_id` and waiting
/// until each session is terminal before the next level. Per-level
/// concurrency is capped at `scheduler.max_parallel`. On any failure in
/// a level, the remaining levels are recorded as
/// `skipped_due_to_upstream` and the walk stops.
pub async fn run_team(
    launcher: Arc<dyn TeamLauncher>,
    scheduler: Scheduler,
    app_default_agent: String,
) -> TeamOutcome {
    run_team_until(
        launcher,
        scheduler,
        app_default_agent,
        CancellationToken::new(),
    )
    .await
}

/// `run_team` that stops when `cancel` fires: no later wave starts, the
/// tasks still spawning or waiting are aborted (their sessions keep
/// running), and `skip_reason` reads `cancelled by user while waiting on
/// wave n`.
pub async fn run_team_until(
    launcher: Arc<dyn TeamLauncher>,
    scheduler: Scheduler,
    app_default_agent: String,
    cancel: CancellationToken,
) -> TeamOutcome {
    run_team_recorded(
        launcher,
        scheduler,
        app_default_agent,
        cancel,
        RunLedger::disabled(),
    )
    .await
}

/// `run_team_until` that also appends the run's stages to `ledger` (#1370).
pub async fn run_team_recorded(
    launcher: Arc<dyn TeamLauncher>,
    scheduler: Scheduler,
    app_default_agent: String,
    cancel: CancellationToken,
    ledger: RunLedger,
) -> TeamOutcome {
    let ledger = Arc::new(Mutex::new(ledger));
    let started = Instant::now();
    let finished: Arc<Mutex<Vec<SessionFacts>>> = Arc::new(Mutex::new(Vec::new()));
    let agent_id = scheduler.agent_for_issue(&app_default_agent);
    let max_parallel = scheduler.max_parallel.max(1);
    let team_name = scheduler.team.name.clone();
    let sem = Arc::new(Semaphore::new(max_parallel));
    // Move the plan out instead of cloning — we own the scheduler.
    let levels: Vec<Vec<IssueNumber>> = scheduler.run.plan;
    record(
        &ledger,
        LedgerEvent::Plan {
            waves: levels.clone(),
        },
    );
    let mut outcome = TeamOutcome::new(team_name);

    for (idx, level) in levels.iter().enumerate() {
        launcher.wave_started(idx);
        let mut handles: Vec<(IssueNumber, tokio::task::JoinHandle<Result<Uuid, String>>)> =
            Vec::with_capacity(level.len());
        let mut cancelled = false;
        for &issue in level {
            let permit = match tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    cancelled = true;
                    break;
                }
                acquired = sem.clone().acquire_owned() => acquired,
            } {
                Ok(p) => p,
                // The semaphore Arc lives until run_team returns and is
                // never explicitly closed, so this branch is unreachable
                // in practice. Treat the failure as a per-issue defensive
                // failure rather than panic so a future refactor that
                // closes the semaphore can't crash the TUI command pump.
                Err(_) => {
                    outcome.failed.push(IssueFailure {
                        issue,
                        reason: "team_runner semaphore closed before acquire".to_string(),
                    });
                    continue;
                }
            };
            let launcher = Arc::clone(&launcher);
            let aid = agent_id.clone();
            let ledger = Arc::clone(&ledger);
            let finished = Arc::clone(&finished);
            handles.push((
                issue,
                tokio::spawn(async move {
                    // The permit spans the whole session, so `max_parallel`
                    // bounds running sessions, not only spawns.
                    let _permit = permit;
                    let session_id = launcher.spawn_for_issue(issue, aid.clone()).await?;
                    record(
                        &ledger,
                        LedgerEvent::Launch {
                            issue,
                            agent_id: aid,
                        },
                    );
                    let verdict = launcher.wait_until_terminal(issue).await;
                    // The PR is made after the verdict; only a clean finish can
                    // still open one.
                    if verdict.is_ok() {
                        settle_pr(&*launcher, issue, PR_SETTLE_TIMEOUT).await;
                    }
                    let facts = launcher.session_facts(issue);
                    if let Some(pr) = record_finish(&ledger, issue, &verdict, facts.as_ref()) {
                        launcher.pr_recorded(pr);
                    }
                    report_off(&ledger, &*launcher);
                    if let Some(facts) = facts {
                        push_finished(&finished, facts);
                    }
                    verdict?;
                    Ok(session_id)
                }),
            ));
        }
        let spawned = handles.len();
        let mut level_had_failure = false;
        for (issue, mut handle) in handles {
            if cancelled {
                handle.abort();
                continue;
            }
            let joined = tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    handle.abort();
                    cancelled = true;
                    continue;
                }
                joined = &mut handle => joined,
            };
            match joined {
                Ok(Ok(_session_id)) => outcome.succeeded.push(issue),
                Ok(Err(reason)) => {
                    outcome.failed.push(IssueFailure { issue, reason });
                    level_had_failure = true;
                }
                Err(join_err) => {
                    // tokio::spawn join failures (panic, task cancelled)
                    // now record the real issue that owned the spawned
                    // task — no more synthetic `issue: 0` sentinel.
                    outcome.failed.push(IssueFailure {
                        issue,
                        reason: format!("spawn task join error: {join_err}"),
                    });
                    level_had_failure = true;
                }
            }
        }
        if cancelled {
            outcome.skip_reason = Some(format!(
                "cancelled by user while waiting on wave {}",
                idx + 1
            ));
            // Issues of this wave that never got a slot are skipped too.
            outcome
                .skipped_due_to_upstream
                .extend(level.iter().skip(spawned).copied());
            for downstream in &levels[idx + 1..] {
                outcome
                    .skipped_due_to_upstream
                    .extend(downstream.iter().copied());
            }
            break;
        }
        if level_had_failure {
            if let Some(first) = outcome.failed.first() {
                outcome.skip_reason = Some(format!(
                    "wave {} failed: #{} {}",
                    idx + 1,
                    first.issue,
                    first.reason
                ));
            }
            for downstream in &levels[idx + 1..] {
                outcome
                    .skipped_due_to_upstream
                    .extend(downstream.iter().copied());
            }
            break;
        }
    }
    let finished = finished.lock().map(|f| f.clone()).unwrap_or_default();
    record(
        &ledger,
        LedgerEvent::RunEnd {
            succeeded: outcome.succeeded.len(),
            failed: outcome.failed.len(),
            skipped: outcome.skipped_due_to_upstream.len(),
            cost_usd: finished.iter().map(|f| f.cost_usd).sum(),
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            sessions: finished.iter().map(SessionFacts::ledger_session).collect(),
        },
    );
    report_off(&ledger, &*launcher);
    outcome
}

#[cfg(test)]
#[path = "team_runner_tests.rs"]
mod tests;
