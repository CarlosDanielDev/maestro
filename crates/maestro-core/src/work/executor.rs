#![allow(dead_code)] // Reason: work executor for session orchestration — to be wired into main pipeline
use super::queue::{QueuedItem, WorkQueue};
use super::queue_ledger::QueueLedger;
use crate::session::team_runner::SessionFacts;
use crate::work::run_ledger::{Outcome, RunLedger};
use anyhow::{Result, bail};

/// Execution state of a single queue item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueItemState {
    Pending,
    Running,
    Succeeded,
    Failed,
    Skipped,
}

/// A tracked item inside the executor, combining queue position with runtime state.
#[derive(Debug, Clone)]
pub struct ExecutorItem {
    pub queued: QueuedItem,
    pub state: QueueItemState,
    pub session_id: Option<uuid::Uuid>,
}

/// User decision when a queue item fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureAction {
    Retry,
    Skip,
    Abort,
}

/// The overall state of the queue executor state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorPhase {
    /// No item is currently executing; ready to advance.
    Idle,
    /// A session is running for the current item.
    Running { current_index: usize },
    /// The current item failed; awaiting user decision.
    AwaitingDecision { failed_index: usize },
    /// All items processed (or aborted).
    Finished,
}

/// Manages sequential execution of a validated WorkQueue.
pub struct QueueExecutor {
    items: Vec<ExecutorItem>,
    phase: ExecutorPhase,
    /// `h` on the run loop (#1287): start nothing new; the running item
    /// finishes.
    held: bool,
    /// `S` on the run loop (#1287): the run ends once the running item
    /// does. Items not started stay `Pending`.
    stopped: bool,
    /// #1613: the run ledger; disabled unless `with_ledger`.
    ledger: QueueLedger,
}

impl QueueExecutor {
    /// Create an executor from a confirmed WorkQueue.
    pub fn new(queue: &WorkQueue) -> Self {
        let items = queue
            .items()
            .iter()
            .cloned()
            .map(|queued| ExecutorItem {
                queued,
                state: QueueItemState::Pending,
                session_id: None,
            })
            .collect();

        Self {
            items,
            phase: ExecutorPhase::Idle,
            held: false,
            stopped: false,
            ledger: QueueLedger::disabled(),
        }
    }

    /// Write this run's stages to `ledger` (#1613), launching as
    /// `agent_id`. Writes `plan` now.
    pub fn with_ledger(mut self, ledger: RunLedger, agent_id: impl Into<String>) -> Self {
        self.ledger = QueueLedger::open(ledger, agent_id.into(), &self.items);
        self
    }

    /// Hold (`true`) or resume (`false`) the queue (#1287). A held queue
    /// launches nothing new; the caller checks it before `advance`.
    pub fn set_held(&mut self, held: bool) {
        self.held = held;
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Stop the run (#1287): nothing new starts and the run is finished
    /// once no item runs. Items not started stay `Pending`.
    pub fn stop(&mut self) {
        self.stopped = true;
        if !matches!(self.phase, ExecutorPhase::Running { .. }) {
            self.phase = ExecutorPhase::Finished;
        }
        self.end_if_finished();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Current execution phase.
    pub fn phase(&self) -> ExecutorPhase {
        self.phase
    }

    /// All tracked items (for progress bar rendering).
    pub fn items(&self) -> &[ExecutorItem] {
        &self.items
    }

    /// Number of completed items (Succeeded + Skipped).
    pub fn completed_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i.state, QueueItemState::Succeeded | QueueItemState::Skipped))
            .count()
    }

    /// Total number of items.
    pub fn total_count(&self) -> usize {
        self.items.len()
    }

    /// Advance to the next pending item. Returns the QueuedItem to launch,
    /// or None if all items are done.
    pub fn advance(&mut self) -> Result<Option<&QueuedItem>> {
        if !matches!(self.phase, ExecutorPhase::Idle) {
            bail!(
                "cannot advance queue while executor is in {:?} phase",
                self.phase
            );
        }

        let next = (self.items.iter())
            .position(|i| i.state == QueueItemState::Pending)
            .filter(|_| !self.stopped);

        match next {
            Some(idx) => {
                self.items[idx].state = QueueItemState::Running;
                self.phase = ExecutorPhase::Running { current_index: idx };
                self.ledger.launch(self.items[idx].queued.issue_number);
                Ok(Some(&self.items[idx].queued))
            }
            None => {
                self.phase = ExecutorPhase::Finished;
                self.end_if_finished();
                Ok(None)
            }
        }
    }

    /// Mark the currently running item as having a session ID.
    pub fn set_session_id(&mut self, session_id: uuid::Uuid) {
        if let ExecutorPhase::Running { current_index } = self.phase {
            self.items[current_index].session_id = Some(session_id);
        }
    }

    /// Issue number of the running item, if an item is running.
    pub fn running_issue(&self) -> Option<u64> {
        match self.phase {
            ExecutorPhase::Running { current_index } => {
                Some(self.items[current_index].queued.issue_number)
            }
            _ => None,
        }
    }

    /// Session id recorded for the running item, if any.
    pub fn running_session_id(&self) -> Option<uuid::Uuid> {
        match self.phase {
            ExecutorPhase::Running { current_index } => self.items[current_index].session_id,
            _ => None,
        }
    }

    /// Session id recorded for the item the executor is still deciding on:
    /// the running item, or the failed one awaiting the user's decision.
    pub fn deciding_session_id(&self) -> Option<uuid::Uuid> {
        match self.phase {
            ExecutorPhase::Running { current_index: i }
            | ExecutorPhase::AwaitingDecision { failed_index: i } => self.items[i].session_id,
            _ => None,
        }
    }

    /// Notify the executor that the current session completed successfully.
    pub fn mark_success(&mut self) {
        self.settle(Outcome::Success, None);
    }

    /// Notify the executor that the current session failed. A stopped run
    /// asks nothing: it is finished.
    pub fn mark_failure(&mut self) {
        self.settle(Outcome::Failed, None);
    }

    /// Settle the running item with `outcome` and its session's `facts`
    /// (#1613: written to the ledger). Anything but `Success` fails it.
    pub fn settle(&mut self, outcome: Outcome, facts: Option<SessionFacts>) {
        let ExecutorPhase::Running { current_index } = self.phase else {
            return;
        };
        let issue = self.items[current_index].queued.issue_number;
        self.ledger.terminal(issue, outcome, facts);
        if outcome == Outcome::Success {
            self.items[current_index].state = QueueItemState::Succeeded;
            self.phase = if self.has_remaining() {
                ExecutorPhase::Idle
            } else {
                ExecutorPhase::Finished
            };
        } else {
            self.items[current_index].state = QueueItemState::Failed;
            self.phase = if self.stopped {
                ExecutorPhase::Finished
            } else {
                ExecutorPhase::AwaitingDecision {
                    failed_index: current_index,
                }
            };
        }
        self.end_if_finished();
    }

    /// Apply a user decision on the failed item.
    pub fn apply_decision(&mut self, action: FailureAction) {
        if let ExecutorPhase::AwaitingDecision { failed_index } = self.phase {
            match action {
                FailureAction::Retry => {
                    self.items[failed_index].state = QueueItemState::Pending;
                    self.items[failed_index].session_id = None;
                    self.phase = ExecutorPhase::Idle;
                }
                FailureAction::Skip => {
                    self.items[failed_index].state = QueueItemState::Skipped;
                    self.phase = if self.has_remaining() {
                        ExecutorPhase::Idle
                    } else {
                        ExecutorPhase::Finished
                    };
                }
                FailureAction::Abort => {
                    self.phase = ExecutorPhase::Finished;
                }
            }
            self.end_if_finished();
        }
    }

    /// Whether all items are Succeeded/Skipped (or aborted).
    pub fn is_finished(&self) -> bool {
        self.phase == ExecutorPhase::Finished
    }

    /// #1613: a finished run writes `run_end` (once).
    fn end_if_finished(&mut self) {
        if self.is_finished() {
            self.ledger.run_end(&self.items);
        }
    }

    /// Returns true if there are still Pending items the run will start.
    fn has_remaining(&self) -> bool {
        !self.stopped
            && self
                .items
                .iter()
                .any(|i| i.state == QueueItemState::Pending)
    }
}

#[cfg(test)]
#[path = "executor_tests.rs"]
mod tests;
