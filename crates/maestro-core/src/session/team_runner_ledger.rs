//! Run ledger glue for the team runner (#1370): what the runner reads from
//! a finished session, and how each stage is written to the ledger.

use super::{HOLLOW_REASON, TeamLauncher};
use crate::state::types::IssueNumber;
use crate::work::run_ledger::{LedgerEvent, LedgerSession, Outcome, RunLedger};
use std::sync::Mutex;
use std::time::Duration;
use uuid::Uuid;

/// What the run ledger reads about one finished session (#1370).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionFacts {
    pub id: Uuid,
    pub model: String,
    pub branch: Option<String>,
    pub cost_usd: f64,
    /// `Some(passed)` when gates ran, `None` when none did.
    pub gates: Option<bool>,
    pub pr_number: Option<u64>,
}

impl SessionFacts {
    pub fn ledger_session(&self) -> LedgerSession {
        LedgerSession {
            id: self.id.to_string(),
            model: self.model.clone(),
            branch: self.branch.clone(),
        }
    }
}

pub(super) fn push_finished(finished: &Mutex<Vec<SessionFacts>>, facts: SessionFacts) {
    if let Ok(mut finished) = finished.lock() {
        finished.push(facts);
    }
}

pub(super) fn record(ledger: &Mutex<RunLedger>, event: LedgerEvent) {
    if let Ok(mut ledger) = ledger.lock() {
        ledger.record(&event);
    }
}

/// Tell `launcher` when the ledger is off, so no later line (a PR's
/// `merge`) lands in its file (#1637).
pub(super) fn report_off(ledger: &Mutex<RunLedger>, launcher: &dyn TeamLauncher) {
    if ledger.lock().is_ok_and(|l| !l.is_enabled()) {
        launcher.ledger_off();
    }
}

/// Map a session's verdict to the ledger: `hollow` is never `success`.
/// Returns the PR whose `pr` line the ledger now holds while it is still
/// on, so the caller can announce it (#1612).
pub(super) fn record_finish(
    ledger: &Mutex<RunLedger>,
    issue: IssueNumber,
    verdict: &Result<(), String>,
    facts: Option<&SessionFacts>,
) -> Option<u64> {
    let outcome = match verdict.as_ref().map_err(String::as_str) {
        Ok(()) => Outcome::Success,
        Err(HOLLOW_REASON) => Outcome::Hollow,
        Err(_) => Outcome::Failed,
    };
    let mut ledger = ledger.lock().ok()?;
    record_terminal(&mut ledger, issue, outcome, facts);
    let pr_number = facts.and_then(|f| f.pr_number)?;
    ledger.is_enabled().then_some(pr_number)
}

/// Write how `issue`'s session ended; the team runner and the queue
/// executor (#1613) share it. Gates and PR are written only when they
/// exist (#1370), never inferred from the outcome. Order: terminal,
/// gates, pr.
pub fn record_terminal(
    ledger: &mut RunLedger,
    issue: IssueNumber,
    outcome: Outcome,
    facts: Option<&SessionFacts>,
) {
    ledger.record(&LedgerEvent::SessionTerminal {
        issue,
        outcome,
        session: facts.map(SessionFacts::ledger_session),
    });
    if let Some(passed) = facts.and_then(|f| f.gates) {
        ledger.record(&LedgerEvent::Gates { issue, passed });
    }
    if let Some(pr_number) = facts.and_then(|f| f.pr_number) {
        ledger.record(&LedgerEvent::Pr { issue, pr_number });
    }
}

/// How long the runner waits for a finished session's PR step before it
/// writes the ledger without a `pr` event (#1370). The wait holds the
/// issue's parallel slot, so it stays short: a healthy PR step settles in
/// seconds.
pub(super) const PR_SETTLE_TIMEOUT: Duration = Duration::from_secs(30);

/// Wait for `issue`'s PR step to settle, at most `timeout`. `false` when
/// the signal never came: the caller records no PR and nothing false, and
/// a warning names the issue.
pub(super) async fn settle_pr(
    launcher: &dyn TeamLauncher,
    issue: IssueNumber,
    timeout: Duration,
) -> bool {
    let settled = tokio::time::timeout(timeout, launcher.wait_for_pr_settled(issue))
        .await
        .is_ok();
    if !settled {
        tracing::warn!(
            issue,
            "PR step never signalled settle; no `pr` event written to the ledger"
        );
    }
    settled
}
