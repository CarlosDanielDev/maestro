//! #1613: the run ledger of a queue run covers the stages the run loop
//! screen shows, read from the same executor.

use super::tests::{base_app, issue};
use super::view::{RowState, RunView};
use crate::session::types::{Session, SessionStatus};
use crate::tui::app::{App, TuiMode};
use crate::work::dependencies::DependencyGraph;
use crate::work::executor::{FailureAction, QueueExecutor};
use crate::work::queue::WorkQueue;
use crate::work::run_ledger::RunLedger;
use crate::work::types::WorkItem;
use serde_json::Value;
use std::path::Path;

fn ledger_app(issues: &[u64], path: &Path) -> App {
    let mut app = base_app();
    let items: Vec<WorkItem> = issues
        .iter()
        .map(|&n| WorkItem::from_issue(issue(n)))
        .collect();
    let queue = WorkQueue::validate_selection(issues, &DependencyGraph::build(&items))
        .expect("independent queue");
    app.queue_executor =
        Some(QueueExecutor::new(&queue).with_ledger(RunLedger::new(path.to_path_buf()), "claude"));
    app.tui_mode = TuiMode::QueueExecution;
    app.advance_queue_and_launch();
    app
}

/// The running item's session ends with `status`, then the app settles it.
fn end_item(app: &mut App, issue: u64, status: SessionStatus, hollow: bool) {
    let mut s = Session::new(
        "work".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
    s.status = status;
    s.is_hollow_completion = hollow;
    s.cost_usd = 0.25;
    let id = s.id;
    app.pool.enqueue(s);
    for promoted in app.pool.try_promote() {
        if promoted == id {
            app.pool.finalize_and_teardown(id);
        }
    }
    app.queue_executor.as_mut().unwrap().set_session_id(id);
    app.settle_queue_item();
}

fn ledger(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .expect("ledger file")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect()
}

/// The stage a row shows, in the ledger's words.
fn row_stage(state: RowState) -> &'static str {
    match state {
        RowState::Next | RowState::NotRun => "none",
        RowState::Session(_) => "launch",
        RowState::Done => "success",
        RowState::Failed | RowState::NeedsYou | RowState::Skipped => "not success",
    }
}

/// The last stage the ledger wrote for `issue`.
fn ledger_stage(lines: &[Value], issue: u64) -> &'static str {
    let last = lines
        .iter()
        .rfind(|l| l["issue"] == issue && l["event"] != "gates" && l["event"] != "pr");
    match last {
        None => "none",
        Some(l) if l["event"] == "launch" => "launch",
        Some(l) if l["outcome"] == "success" => "success",
        Some(_) => "not success",
    }
}

fn assert_stages_match(app: &App, path: &Path, step: &str) {
    let view = RunView::from_app(app).expect("queue run view");
    let lines = ledger(path);
    for row in &view.rows {
        assert_eq!(
            ledger_stage(&lines, row.issue),
            row_stage(row.state),
            "{step}: #{} shows {:?}",
            row.issue,
            row.state
        );
    }
}

#[test]
fn run_ledger_matches_run_loop_stages() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("runs").join("run.jsonl");
    let mut app = ledger_app(&[5, 6, 7, 8], &path);
    assert_stages_match(&app, &path, "first item launched");

    end_item(&mut app, 5, SessionStatus::Completed, false);
    assert_stages_match(&app, &path, "first done, second launched");

    end_item(&mut app, 6, SessionStatus::Completed, true);
    assert_stages_match(&app, &path, "second hollow, needs you");
    let lines = ledger(&path);
    let hollow = lines
        .iter()
        .find(|l| l["issue"] == 6 && l["event"] == "session_terminal")
        .expect("terminal for #6");
    assert_eq!(hollow["outcome"], "hollow", "hollow is not success");

    let exec = app.queue_executor.as_mut().unwrap();
    exec.apply_decision(FailureAction::Skip);
    app.advance_queue_and_launch();
    assert_stages_match(&app, &path, "second skipped, third launched");

    app.queue_executor.as_mut().unwrap().stop();
    end_item(&mut app, 7, SessionStatus::Errored, false);
    assert!(app.queue_executor.as_ref().unwrap().is_finished());
    assert_stages_match(&app, &path, "stopped: third failed, fourth not run");

    let lines = ledger(&path);
    let end = lines.last().expect("run_end");
    assert_eq!(end["event"], "run_end");
    assert_eq!(end["succeeded"], 1);
    assert_eq!(end["failed"], 1, "#7 failed");
    assert_eq!(end["skipped"], 2, "#6 skipped and #8 not run");
    assert_eq!(end["cost_usd"], 0.75);
    assert_eq!(end["sessions"].as_array().map(Vec::len), Some(3));
}
