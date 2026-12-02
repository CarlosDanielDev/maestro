//! #1613: a queue run writes the run ledger the team run writes.

use super::super::executor::{FailureAction, QueueExecutor};
use crate::provider::types::Issue;
use crate::session::team_runner::SessionFacts;
use crate::work::dependencies::DependencyGraph;
use crate::work::queue::WorkQueue;
use crate::work::run_ledger::{Outcome, RunLedger};
use crate::work::types::WorkItem;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn queue(issues: &[u64]) -> WorkQueue {
    let items: Vec<WorkItem> = issues
        .iter()
        .map(|&number| {
            WorkItem::from_issue(Issue {
                number,
                title: format!("Issue #{number}"),
                body: String::new(),
                labels: vec![],
                state: "open".to_string(),
                html_url: String::new(),
                milestone: None,
                assignees: vec![],
            })
        })
        .collect();
    WorkQueue::validate_selection(issues, &DependencyGraph::build(&items))
        .expect("independent test queue")
}

fn recorded(issues: &[u64], path: &Path) -> QueueExecutor {
    QueueExecutor::new(&queue(issues)).with_ledger(RunLedger::new(path.to_path_buf()), "claude")
}

fn ledger_path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("runs").join("run.jsonl")
}

fn lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .expect("ledger file")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect()
}

fn events(path: &Path) -> Vec<String> {
    lines(path)
        .iter()
        .map(|l| l["event"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn facts(cost_usd: f64) -> SessionFacts {
    SessionFacts {
        id: uuid::Uuid::from_u128(7),
        model: "opus".into(),
        branch: Some("feat/5".into()),
        cost_usd,
        gates: Some(true),
        pr_number: Some(42),
    }
}

#[test]
fn queue_run_writes_ledger_in_stage_order() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_path(&dir);
    let mut exec = recorded(&[5, 6], &path);
    exec.advance().expect("advance");
    exec.settle(Outcome::Success, Some(facts(0.5)));
    exec.advance().expect("advance");
    exec.mark_success();
    assert!(exec.is_finished());

    assert_eq!(
        events(&path),
        [
            "plan",
            "launch",
            "session_terminal",
            "gates",
            "pr",
            "launch",
            "session_terminal",
            "run_end"
        ]
    );
    let rows = lines(&path);
    assert_eq!(rows[0]["waves"], serde_json::json!([[5], [6]]));
    assert_eq!(rows[1]["issue"], 5);
    assert_eq!(rows[1]["agent_id"], "claude");
    assert_eq!(rows[2]["outcome"], "success");
    assert_eq!(rows[2]["session"]["model"], "opus");
    assert_eq!(rows[5]["issue"], 6);
    let end = &rows[7];
    assert_eq!(end["succeeded"], 2);
    assert_eq!(end["failed"], 0);
    assert_eq!(end["skipped"], 0);
    assert_eq!(end["cost_usd"], 0.5);
    assert_eq!(end["sessions"].as_array().map(Vec::len), Some(1));
}

#[test]
fn queue_run_hollow_is_not_success() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_path(&dir);
    let mut exec = recorded(&[5], &path);
    exec.advance().expect("advance");
    exec.settle(Outcome::Hollow, None);
    exec.apply_decision(FailureAction::Abort);

    let rows = lines(&path);
    let terminal = rows
        .iter()
        .find(|l| l["event"] == "session_terminal")
        .expect("terminal line");
    assert_eq!(terminal["outcome"], "hollow");
    let end = rows.last().expect("run_end");
    assert_eq!(end["event"], "run_end");
    assert_eq!(end["succeeded"], 0);
    assert_eq!(end["failed"], 1);
}

#[test]
fn queue_run_ledger_io_error_is_not_fatal() {
    let dir = tempfile::tempdir().expect("tempdir");
    // The ledger's parent is a file: every write fails.
    let blocker = dir.path().join("runs");
    std::fs::write(&blocker, "not a dir").expect("blocker file");
    let mut exec = recorded(&[5, 6], &blocker.join("run.jsonl"));

    assert!(exec.advance().expect("advance").is_some());
    exec.settle(Outcome::Success, Some(facts(0.1)));
    assert!(exec.advance().expect("advance").is_some());
    exec.mark_failure();
    exec.apply_decision(FailureAction::Skip);
    assert!(exec.is_finished());
    assert_eq!(exec.completed_count(), 2);
}

#[test]
fn queue_run_stop_writes_run_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_path(&dir);
    let mut exec = recorded(&[5, 6, 7], &path);
    exec.advance().expect("advance");
    exec.stop();
    exec.mark_success();
    assert!(exec.is_finished());
    exec.stop();

    let rows = lines(&path);
    let end = rows.last().expect("run_end");
    assert_eq!(end["event"], "run_end");
    assert_eq!(end["succeeded"], 1);
    assert_eq!(end["failed"], 0);
    assert_eq!(end["skipped"], 2, "not-started items count as skipped");
    assert_eq!(
        events(&path).iter().filter(|e| *e == "run_end").count(),
        1,
        "run_end is written once"
    );

    // Stopped while idle: finished at once, run_end still written.
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_path(&dir);
    let mut exec = recorded(&[5, 6], &path);
    exec.stop();
    assert!(exec.is_finished());
    assert_eq!(events(&path), ["plan", "run_end"]);
    assert_eq!(lines(&path)[1]["skipped"], 2);
}
