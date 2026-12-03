//! Append-only json-lines trace of one run (#1370). One line per stage
//! event, so an outside observer can check the run without the TUI.
//!
//! Privacy: ids, counts, outcomes and timestamps only. No prompt text, env
//! values or tool arguments, and no free-text reasons. A write error logs
//! once and disables the ledger; it never fails the run.

use crate::state::types::IssueNumber;
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How one session ended, as the ledger reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Hollow,
    Failed,
}

/// How an auto-merge ended, as the ledger reports it. No error text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeResult {
    Merged,
    Failed,
}

/// One session as the ledger names it: ids, model and branch only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LedgerSession {
    pub id: String,
    pub model: String,
    pub branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum LedgerEvent {
    /// Waves in launch order.
    Plan { waves: Vec<Vec<IssueNumber>> },
    Launch {
        issue: IssueNumber,
        agent_id: String,
    },
    SessionTerminal {
        issue: IssueNumber,
        outcome: Outcome,
        session: Option<LedgerSession>,
    },
    /// Only for sessions that reached a gate verdict.
    Gates { issue: IssueNumber, passed: bool },
    /// Only for sessions whose issue opened a PR.
    Pr { issue: IssueNumber, pr_number: u64 },
    /// Written by the CI poller when auto-merge finishes, usually after
    /// `run_end`: `run_end` closes the run's own stages, not its merges.
    Merge { pr_number: u64, result: MergeResult },
    RunEnd {
        succeeded: usize,
        failed: usize,
        skipped: usize,
        cost_usd: f64,
        duration_ms: u64,
        sessions: Vec<LedgerSession>,
    },
}

#[derive(Serialize)]
struct Line<'a> {
    ts: u64,
    #[serde(flatten)]
    event: &'a LedgerEvent,
}

/// One event as a json line (without the newline), stamped with `ts`
/// (unix seconds).
pub fn to_line(event: &LedgerEvent, ts: u64) -> serde_json::Result<String> {
    serde_json::to_string(&Line { ts, event })
}

/// Where a run's events go. `disabled()` records nothing.
#[derive(Debug, Default)]
pub struct RunLedger {
    path: Option<PathBuf>,
}

impl RunLedger {
    pub fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    pub fn disabled() -> Self {
        Self { path: None }
    }

    pub fn is_enabled(&self) -> bool {
        self.path.is_some()
    }

    /// Append one event. The first write error logs a warning and turns
    /// the ledger off for the rest of the run.
    pub fn record(&mut self, event: &LedgerEvent) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        if let Err(err) = append(path, event) {
            tracing::warn!(path = %path.display(), error = %err, "run ledger disabled");
            self.path = None;
        }
    }
}

fn append(path: &Path, event: &LedgerEvent) -> std::io::Result<()> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = to_line(event, ts).map_err(std::io::Error::other)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}
