//! #1612 — auto-merge appends a `merge` event to the run ledger of the
//! run that recorded that exact PR, and to no other ledger.

use crate::provider::github::ci::PendingPrCheck;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::types::CiStatus;
use crate::session::team_runner::TeamLauncher;
use crate::tui::app::App;
use crate::tui::team_runner_glue::RealTeamLauncher;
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

/// An app whose CI poll passes and merges each `(pr, issue)` now.
fn app_ready_to_merge(mock: &MockGitHubClient, checks: &[(u64, u64)]) -> App {
    let mut app = crate::tui::make_test_app("ledger-merge-test");
    app.config = Some(config_auto_merge());
    app.github_client = Some(std::sync::Arc::new(mock.clone()));
    for &(pr_number, issue_number) in checks {
        mock.set_ci_status_for_pr(pr_number, CiStatus::Passed);
        app.ci_poller.add_check(PendingPrCheck {
            pr_number,
            issue_number,
            branch: format!("maestro/issue-{issue_number}"),
            created_at: Instant::now(),
            check_count: 0,
            fix_attempt: 0,
            awaiting_fix_ci: false,
        });
    }
    app.ci_poller.last_ci_poll = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    app
}

/// The launcher a team run with its ledger at `path` would use.
fn run_launcher(app: &App, path: &Path) -> RealTeamLauncher {
    let (_watch_tx, sessions) = tokio::sync::watch::channel(Vec::new());
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    RealTeamLauncher {
        tx,
        provider_config: Default::default(),
        sessions,
        prior: Default::default(),
        run_ledgers: app.ci_poller.run_ledgers.clone(),
        ledger_path: path.to_path_buf(),
    }
}

fn lines(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .expect("ledger file")
        .lines()
        .map(|l| serde_json::from_str(l).expect("json line"))
        .collect()
}

/// A run ledger at `dir/name` whose run opened `pr_number` for `ISSUE`.
fn ledger_with_pr(dir: &Path, name: &str, pr_number: u64) -> PathBuf {
    let path = dir.join("runs").join(name);
    RunLedger::new(path.clone()).record(&LedgerEvent::Pr {
        issue: ISSUE,
        pr_number,
    });
    path
}

#[tokio::test]
async fn run_ledger_merge_follows_pr() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_with_pr(dir.path(), "run.jsonl", PR);
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    run_launcher(&app, &path).pr_recorded(PR);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1);
    let lines = lines(&path);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["event"], "pr");
    assert_eq!(lines[1]["event"], "merge");
    assert_eq!(lines[1]["pr_number"], PR);
    assert_eq!(lines[1]["result"], "merged");
}

/// #1637: a run's ledger that turns off after its `pr` line (e.g. its
/// `run_end` write failed) gets no `merge` line, even if the file is
/// writable again by then.
#[tokio::test]
async fn run_ledger_off_after_pr_skips_merge() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_with_pr(dir.path(), "run.jsonl", PR);
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    let launcher = run_launcher(&app, &path);
    launcher.pr_recorded(PR);
    launcher.ledger_off();

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1, "the PR still merges");
    let lines = lines(&path);
    assert_eq!(lines.len(), 1, "no line after the ledger is off: {lines:?}");
}

#[tokio::test]
async fn run_ledger_merge_failure_has_no_message() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = ledger_with_pr(dir.path(), "run.jsonl", PR);
    let mock = MockGitHubClient::new();
    mock.set_merge_pr_error("secret-token-in-stderr");
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    run_launcher(&app, &path).pr_recorded(PR);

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
    // Another run's ledger, for another PR: it must stay untouched.
    let other = dir.path().join("other.jsonl");
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    run_launcher(&app, &other).pr_recorded(PR + 1);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1, "the PR still merges");
    assert!(!other.exists(), "no ledger line for a PR outside a run");
}

/// Judge finding on #1631: a run's issue retried later (solo session or
/// another run) opens a new PR. Its merge must not land in the old run's
/// ledger, which has no `pr` line for that PR.
#[tokio::test]
async fn merge_of_retried_issue_skips_old_run_ledger() {
    let dir = tempfile::tempdir().expect("tempdir");
    // The old run opened PR 99 for ISSUE; its CI failed, so it never merged.
    let old = ledger_with_pr(dir.path(), "old.jsonl", PR - 1);
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    run_launcher(&app, &old).pr_recorded(PR - 1);

    app.poll_ci_status().await;

    assert_eq!(mock.merge_pr_calls().len(), 1, "the retry still merges");
    let lines = lines(&old);
    assert_eq!(lines.len(), 1, "old ledger untouched: {lines:?}");
}

/// Judge finding on #1631: two runs that share an issue each get their
/// own PR's merge, never the other run's.
#[tokio::test]
async fn two_runs_sharing_an_issue_merge_into_their_own_ledgers() {
    let dir = tempfile::tempdir().expect("tempdir");
    let a = ledger_with_pr(dir.path(), "a.jsonl", PR);
    let b = ledger_with_pr(dir.path(), "b.jsonl", PR + 1);
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE), (PR + 1, ISSUE)]);
    run_launcher(&app, &a).pr_recorded(PR);
    run_launcher(&app, &b).pr_recorded(PR + 1);

    app.poll_ci_status().await;

    for (path, pr) in [(&a, PR), (&b, PR + 1)] {
        let lines = lines(path);
        assert_eq!(lines.len(), 2, "{}: {lines:?}", path.display());
        assert_eq!(lines[1]["event"], "merge");
        assert_eq!(lines[1]["pr_number"], pr);
    }
}

#[tokio::test]
async fn run_ledger_merge_io_error_is_not_fatal() {
    let dir = tempfile::tempdir().expect("tempdir");
    // A regular file where a directory is needed: every write fails.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "not a dir").expect("blocker file");
    let path = blocker.join("sub").join("run.jsonl");
    let mock = MockGitHubClient::new();
    let mut app = app_ready_to_merge(&mock, &[(PR, ISSUE)]);
    let launcher = run_launcher(&app, &path);
    launcher.pr_recorded(PR);
    launcher.pr_recorded(PR + 1);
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
    assert_eq!(
        app.ci_poller.run_ledgers.len(),
        0,
        "the failed ledger is off for the rest of the run"
    );
}
