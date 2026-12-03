//! #1612 — the CI poller appends `merge` to the run ledger of the team
//! run that recorded the merged PR's `pr` event.

use crate::work::run_ledger::{LedgerEvent, MergeResult, RunLedger};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// PR number -> ledger path of the team run whose ledger holds that PR's
/// `pr` line. Filled by the run's launcher, read by the CI poller. Keyed
/// by PR, not issue, so a retried issue or two runs sharing an issue can
/// never write into the wrong ledger.
#[derive(Debug, Clone, Default)]
pub struct RunLedgers(Arc<Mutex<HashMap<u64, PathBuf>>>);

impl RunLedgers {
    /// The run's ledger at `path` now holds a `pr` line for `pr_number`.
    pub fn note_pr(&self, pr_number: u64, path: PathBuf) {
        if let Ok(mut map) = self.0.lock() {
            map.insert(pr_number, path);
        }
    }

    /// The run's ledger at `path` is off: none of its PRs gets a `merge`
    /// line (#1637).
    pub fn forget_ledger(&self, path: &Path) {
        if let Ok(mut map) = self.0.lock() {
            map.retain(|_, p| p != path);
        }
    }

    /// PRs still waiting for their `merge` line.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.0.lock().map(|map| map.len()).unwrap_or(0)
    }

    /// Append `merge` for `pr_number` to its run's ledger, if a ledgered
    /// run opened it. A write error turns that ledger off for the run's
    /// other PRs; the merge itself is unaffected.
    pub(super) fn record_merge(&self, pr_number: u64, result: MergeResult) {
        let Ok(mut map) = self.0.lock() else {
            return;
        };
        let Some(path) = map.remove(&pr_number) else {
            return;
        };
        let mut ledger = RunLedger::new(path.clone());
        ledger.record(&LedgerEvent::Merge { pr_number, result });
        if !ledger.is_enabled() {
            map.retain(|_, p| *p != path);
        }
    }
}
