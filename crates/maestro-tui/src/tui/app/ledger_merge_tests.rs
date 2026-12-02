//! #1612 — auto-merge appends a `merge` event to the run ledger of the
//! run that opened the PR.

use crate::provider::github::ci::PendingPrCheck;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::types::CiStatus;
use crate::tui::app::App;
use crate::work::run_ledger::{LedgerEvent, RunLedger};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ISSUE: u64 = 42;
const PR: u64 = 100;

fn config_auto_merge() -> crate::config::Config {
    let toml_str = r#"
[project]
repo = "owner/repo"
[sessions]
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[github]
auto_merge = true
[notifications]
"#;
    toml::from_str(toml_str).expect("test config parse")
}

/// An app whose CI poll for `PR` (on `ISSUE`) passes and merges now.
fn app_ready_to_merge(mock: &MockGitHubClient) -> App {
    let mut app = crate::tui::make_test_app("ledger-merge-test");
    app.config = Some(config_auto_merge());
    mock.set_ci_status_for_pr(PR, CiStatus::Passed);
    app.github_client = Some(std::sync::Arc::new(mock.clone()));
    let past = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    app.ci_poller.add_check(PendingPrCheck {
        pr_number: PR,
        issue_number: ISSUE,
        branch: "maestro/issue-42".into(),
        created_at: Instant::now(),
        check_count: 0,
        fix_attempt: 0,
        awaiting_fix_ci: false,
    });
    app.ci_poller.last_ci_poll = past;
    app
}

fn lines(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .expect("ledger file")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect()
}

fn ledger_with_pr(dir: &Path) -> PathBuf {
    let path = dir.join("runs").join("run.jsonl");
    RunLedger::new(path.clone()).record(&LedgerEvent::Pr {
        issue: ISSUE,
        pr_number: PR,
    });
    path
}

#[tokio::test]
async fn run_ledger_merge_follows_pr() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_with_pr(dir.path());
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock);
    app.ci_poller.track_run_ledger(&[vec![ISSUE]], &path);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1);
    let lines = lines(&path);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["event"], "pr");
    assert_eq!(lines[1]["event"], "merge");
    assert_eq!(lines[1]["pr_number"], PR);
    assert_eq!(lines[1]["result"], "merged");
}

#[tokio::test]
async fn run_ledger_merge_failure_has_no_message() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_with_pr(dir.path());
    let mock = MockGitHubClient::new();
    mock.set_merge_pr_error("secret-token-in-stderr");
    let mut app = app_ready_to_merge(&mock);
    app.ci_poller.track_run_ledger(&[vec![ISSUE]], &path);

    app.poll_ci_status().await;

    let text = std::fs::read_to_string(&path).expect("ledger file");
    assert!(!text.contains("secret-token-in-stderr"), "{text}");
    let lines = lines(&path);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["event"], "merge");
    assert_eq!(lines[1]["pr_number"], PR);
    assert_eq!(lines[1]["result"], "failed");
    let keys: Vec<&String> = lines[1].as_object().expect("object").keys().collect();
    assert_eq!(keys.len(), 4, "only ts, event, pr_number, result: {keys:?}");
}

#[tokio::test]
async fn merge_without_ledger_writes_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Another run's ledger, for another issue: it must stay untouched.
    let other = dir.path().join("other.jsonl");
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock);
    app.ci_poller.track_run_ledger(&[vec![ISSUE + 1]], &other);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1, "the PR still merges");
    assert!(!other.exists(), "no ledger line for a PR outside a run");
}

#[tokio::test]
async fn run_ledger_merge_io_error_is_not_fatal() {
    let dir = tempfile::tempdir().expect("tempdir");
    // A regular file where a directory is needed: every write fails.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "not a dir").expect("blocker file");
    let path = blocker.join("sub").join("run.jsonl");
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock);
    app.ci_poller
        .track_run_ledger(&[vec![ISSUE], vec![ISSUE + 1]], &path);
    assert_eq!(app.ci_poller.run_ledgers.len(), 2);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1);
    assert!(
        app.activity_log
            .entries()
            .iter()
            .any(|e| e.message == "Auto-merged"),
        "merge result unchanged by the ledger error"
    );
    assert!(
        app.ci_poller.run_ledgers.is_empty(),
        "the failed ledger is off for the rest of the run"
    );
}
