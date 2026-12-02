//! Run ledger glue for the queue executor (#1613): the run loop screen and
//! the ledger read the same executor, so the two cannot drift. A write
//! error never fails the run (see [`RunLedger::record`]).

use super::executor::{ExecutorItem, QueueItemState};
use crate::session::team_runner::{SessionFacts, record_terminal};
use crate::state::types::IssueNumber;
use crate::work::run_ledger::{LedgerEvent, Outcome, RunLedger};
use std::time::Instant;

/// The executor's ledger and what `run_end` needs. Disabled by default.
pub(super) struct QueueLedger {
    ledger: RunLedger,
    agent_id: String,
    started: Instant,
    sessions: Vec<SessionFacts>,
    ended: bool,
}

impl QueueLedger {
    pub(super) fn disabled() -> Self {
        Self::new(RunLedger::disabled(), String::new())
    }

    /// A ledger for a run of `items`: writes `plan`, one wave per item in
    /// queue order.
    pub(super) fn open(ledger: RunLedger, agent_id: String, items: &[ExecutorItem]) -> Self {
        let mut this = Self::new(ledger, agent_id);
        let waves = items.iter().map(|i| vec![i.queued.issue_number]).collect();
        this.ledger.record(&LedgerEvent::Plan { waves });
        this
    }

    fn new(ledger: RunLedger, agent_id: String) -> Self {
        Self {
            ledger,
            agent_id,
            started: Instant::now(),
            sessions: Vec::new(),
            ended: false,
        }
    }

    pub(super) fn launch(&mut self, issue: IssueNumber) {
        self.ledger.record(&LedgerEvent::Launch {
            issue,
            agent_id: self.agent_id.clone(),
        });
    }

    pub(super) fn terminal(
        &mut self,
        issue: IssueNumber,
        outcome: Outcome,
        facts: Option<SessionFacts>,
    ) {
        record_terminal(&mut self.ledger, issue, outcome, facts.as_ref());
        self.sessions.extend(facts);
    }

    /// Write `run_end` once. Items never started (a stop or an abort)
    /// count as skipped.
    pub(super) fn run_end(&mut self, items: &[ExecutorItem]) {
        if self.ended {
            return;
        }
        self.ended = true;
        let count = |f: fn(QueueItemState) -> bool| items.iter().filter(|i| f(i.state)).count();
        self.ledger.record(&LedgerEvent::RunEnd {
            succeeded: count(|s| s == QueueItemState::Succeeded),
            failed: count(|s| s == QueueItemState::Failed),
            skipped: count(|s| matches!(s, QueueItemState::Skipped | QueueItemState::Pending)),
            cost_usd: self.sessions.iter().map(|f| f.cost_usd).sum(),
            duration_ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            sessions: self
                .sessions
                .iter()
                .map(SessionFacts::ledger_session)
                .collect(),
        });
    }
}

#[cfg(test)]
#[path = "queue_ledger_tests.rs"]
mod tests;
