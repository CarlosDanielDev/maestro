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

/// #1753: a session for `issue` moved into a pool slot with `status`.
fn active(app: &mut App, issue: u64, path: &[SessionStatus]) -> uuid::Uuid {
    use crate::session::transition::TransitionReason as R;
    let s = Session::new(
        "work".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
    let id = s.id;
    app.pool.enqueue(s);
    assert!(app.pool.try_promote().contains(&id), "promoted");
    let managed = app.pool.get_active_mut(id).expect("active");
    for &to in path {
        managed
            .session
            .transition_to(to, R::Spawned)
            .expect("transition");
    }
    id
}

/// #1753: Kill the queue's #18 after a stderr error already spawned its
/// retry. Nothing keeps working on #18, the queue starts #14, and the run
/// ends with `run_end`.
#[tokio::test]
async fn queue_continues_after_kill() {
    use SessionStatus::{Errored, Retrying, Running, Spawning};
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("runs").join("run.jsonl");
    let mut app = ledger_app(&[18, 14], &path);
    let parent = active(&mut app, 18, &[Spawning, Running, Errored, Retrying]);
    let child = active(&mut app, 18, &[Spawning, Running]);
    app.pool.get_active_mut(child).unwrap().session.retry_count = 1;
    app.queue_executor.as_mut().unwrap().set_session_id(child);

    app.kill_selected_session(parent).await;
    assert!(
        (app.activity_log.entries().iter())
            .any(|e| e.message == "Retry 1 stopped with the killed session"),
        "the stopped retry is named on screen"
    );
    for id in [parent, child] {
        if app
            .pool
            .get_session(id)
            .is_some_and(|s| s.status.is_terminal())
        {
            app.pool.finalize(id);
        }
    }
    app.settle_queue_item();

    let live: Vec<_> = (app.pool.all_sessions().into_iter())
        .filter(|s| s.issue_number == Some(18) && !s.status.is_terminal())
        .map(|s| s.status)
        .collect();
    assert!(live.is_empty(), "nothing still works on #18: {live:?}");
    let exec = app.queue_executor.as_ref().unwrap();
    assert_eq!(exec.running_issue(), Some(14), "the queue moves on to #14");
    let lines = ledger(&path);
    assert!(
        lines
            .iter()
            .any(|l| l["event"] == "launch" && l["issue"] == 14),
        "the ledger records the launch of #14"
    );

    end_item(&mut app, 14, SessionStatus::Completed, false);
    let lines = ledger(&path);
    assert_eq!(lines.last().expect("run_end")["event"], "run_end");
}

/// #1753: only a Kill skips on its own. A real failure still waits for the
/// user's retry / skip / abort, and nothing else is launched.
#[test]
fn queue_failure_without_kill_still_asks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("runs").join("run.jsonl");
    let mut app = ledger_app(&[18, 14], &path);

    end_item(&mut app, 18, SessionStatus::Errored, false);

    let exec = app.queue_executor.as_ref().unwrap();
    assert_eq!(
        exec.phase(),
        crate::work::executor::ExecutorPhase::AwaitingDecision { failed_index: 0 }
    );
    let lines = ledger(&path);
    assert!(!lines.iter().any(|l| l["issue"] == 14), "#14 waits");
}

/// #1753: finalize the running #18, stopped without a user Kill (a
/// `Retrying` one ends `Killed` here, as the sweep does), then settle it.
/// Returns the executor phase.
fn settle_after(app: &mut App, id: uuid::Uuid) -> crate::work::executor::ExecutorPhase {
    app.pool.finalize(id);
    app.queue_executor.as_mut().unwrap().set_session_id(id);
    app.settle_queue_item();
    app.queue_executor.as_ref().unwrap().phase()
}

fn asks() -> crate::work::executor::ExecutorPhase {
    crate::work::executor::ExecutorPhase::AwaitingDecision { failed_index: 0 }
}

/// #1753: only a user's Kill skips. The file-conflict policy's kill still
/// asks retry / skip / abort.
#[test]
fn queue_conflict_kill_still_asks() {
    use crate::session::transition::TransitionReason as R;
    use SessionStatus::{Killed, Running, Spawning};
    let dir = tempfile::tempdir().expect("tempdir");
    let mut app = ledger_app(&[18, 14], &dir.path().join("run.jsonl"));
    let id = active(&mut app, 18, &[Spawning, Running]);
    let s = &mut app.pool.get_active_mut(id).unwrap().session;
    s.transition_to(Killed, R::ConflictPolicy).expect("kill");

    assert_eq!(settle_after(&mut app, id), asks());
}

/// #1753: a `Retrying` parent ended by its own finalize (no user Kill)
/// still asks.
#[test]
fn queue_retrying_parent_finalize_still_asks() {
    use SessionStatus::{Errored, Retrying, Running, Spawning};
    let dir = tempfile::tempdir().expect("tempdir");
    let mut app = ledger_app(&[18, 14], &dir.path().join("run.jsonl"));
    let id = active(&mut app, 18, &[Spawning, Running, Errored, Retrying]);

    assert_eq!(settle_after(&mut app, id), asks());
}

/// #1753: `n` at the pre-spawn budget gate drops the session; the queue
/// still asks.
#[tokio::test]
async fn queue_budget_gate_drop_still_asks() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut app = ledger_app(&[18, 14], &dir.path().join("run.jsonl"));
    let id = active(&mut app, 18, &[]);
    app.resolve_budget_prespawn('n', id).await;
    assert_eq!(
        app.pool.get_session(id).map(|s| s.status),
        Some(SessionStatus::Killed),
        "`n` drops it"
    );

    assert_eq!(settle_after(&mut app, id), asks());
}
