//! #1612 — the CI poller appends `merge` to the run ledger of the team
//! run that owns the merged PR's issue.

use super::CiPoller;
use crate::work::run_ledger::{LedgerEvent, MergeResult, RunLedger};
use std::path::Path;

impl CiPoller {
    /// Remember that every issue in `waves` belongs to the run whose
    /// ledger is at `path`.
    pub fn track_run_ledger(&mut self, waves: &[Vec<u64>], path: &Path) {
        for issue in waves.iter().flatten() {
            self.run_ledgers.insert(*issue, path.to_path_buf());
        }
    }

    /// Append the `merge` event for `issue`'s PR to its run's ledger, if
    /// the issue belongs to a ledgered run. A write error turns that
    /// ledger off for the run's other issues; the merge is unaffected.
    pub(super) fn record_merge(&mut self, issue: u64, pr_number: u64, result: MergeResult) {
        let Some(path) = self.run_ledgers.remove(&issue) else {
            return;
        };
        let mut ledger = RunLedger::new(path.clone());
        ledger.record(&LedgerEvent::Merge { pr_number, result });
        if !ledger.is_enabled() {
            self.run_ledgers.retain(|_, p| *p != path);
        }
    }
}
