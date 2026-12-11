use super::App;
use crate::provider::github::ci::PendingPrCheck;
use crate::provider::types::{CheckRun, CiStatus};
use crate::tui::activity_log::LogLevel;
use crate::work::run_ledger::MergeResult;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// CI polling state, grouped for testability.
///
/// Tracks pending PR checks, last poll time, and per-PR check run details.
/// Owned by `App` and accessed via `app.ci_poller`.
#[derive(Debug)]
pub struct CiPoller {
    pub pending_pr_checks: Vec<PendingPrCheck>,
    pub last_ci_poll: Instant,
    pub ci_check_details: HashMap<u64, Vec<CheckRun>>,
    /// Where each PR's `merge` event goes (#1612).
    pub run_ledgers: RunLedgers,
}

impl Default for CiPoller {
    fn default() -> Self {
        Self {
            pending_pr_checks: Vec::new(),
            last_ci_poll: Instant::now(),
            ci_check_details: HashMap::new(),
            run_ledgers: RunLedgers::default(),
        }
    }
}

impl CiPoller {
    /// Returns true if a poll should happen (interval elapsed and checks pending).
    pub fn should_poll(&self, interval: Duration) -> bool {
        self.last_ci_poll.elapsed() >= interval && !self.pending_pr_checks.is_empty()
    }

    /// Record that a poll just happened.
    pub fn mark_polled(&mut self) {
        self.last_ci_poll = Instant::now();
    }

    /// Add a new pending PR check.
    pub fn add_check(&mut self, check: PendingPrCheck) {
        self.pending_pr_checks.push(check);
    }

    /// Remove completed checks by index (must be sorted ascending).
    pub fn remove_completed(&mut self, indices: &[usize]) {
        debug_assert!(
            indices.windows(2).all(|w| w[0] <= w[1]),
            "remove_completed requires sorted ascending indices"
        );
        for &i in indices {
            let pr_number = self.pending_pr_checks[i].pr_number;
            self.ci_check_details.remove(&pr_number);
        }
        for &i in indices.iter().rev() {
            self.pending_pr_checks.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_check(pr: u64) -> PendingPrCheck {
        PendingPrCheck {
            pr_number: pr,
            issue_number: pr,
            branch: format!("feat/issue-{}", pr),
            created_at: Instant::now(),
            check_count: 0,
            fix_attempt: 0,
            awaiting_fix_ci: false,
        }
    }

    #[test]
    fn should_poll_returns_false_when_no_checks() {
        let poller = CiPoller::default();
        assert!(!poller.should_poll(Duration::from_secs(30)));
    }

    #[test]
    fn should_poll_returns_false_when_interval_not_elapsed() {
        let mut poller = CiPoller::default();
        poller.add_check(make_check(1));
        poller.mark_polled();
        assert!(!poller.should_poll(Duration::from_secs(30)));
    }

    #[test]
    fn should_poll_returns_true_when_interval_elapsed_and_checks_pending() {
        let mut poller = CiPoller::default();
        poller.add_check(make_check(1));
        poller.last_ci_poll = Instant::now() - Duration::from_secs(60);
        assert!(poller.should_poll(Duration::from_secs(30)));
    }

    #[test]
    fn add_check_appends_to_pending() {
        let mut poller = CiPoller::default();
        poller.add_check(make_check(42));
        assert_eq!(poller.pending_pr_checks.len(), 1);
        assert_eq!(poller.pending_pr_checks[0].pr_number, 42);
    }

    #[test]
    fn remove_completed_cleans_up_checks_and_details() {
        let mut poller = CiPoller::default();
        poller.add_check(make_check(1));
        poller.add_check(make_check(2));
        poller.add_check(make_check(3));
        poller.ci_check_details.insert(1, vec![]);
        poller.ci_check_details.insert(2, vec![]);

        poller.remove_completed(&[0, 2]); // remove PR #1 and #3
        assert_eq!(poller.pending_pr_checks.len(), 1);
        assert_eq!(poller.pending_pr_checks[0].pr_number, 2);
        assert!(!poller.ci_check_details.contains_key(&1));
        assert!(poller.ci_check_details.contains_key(&2));
    }
}

impl App {
    pub(super) async fn poll_ci_status(&mut self) {
        let ci_poll_interval = self
            .config
            .as_ref()
            .map(|c| Duration::from_secs(c.gates.ci_poll_interval_secs))
            .unwrap_or(Duration::from_secs(30));

        if !self.ci_poller.should_poll(ci_poll_interval) {
            return;
        }
        self.ci_poller.mark_polled();

        let Some(provider) = self.github_client.take() else {
            self.activity_log.push_simple(
                "CI".into(),
                "CI polling skipped: no repository provider configured".into(),
                LogLevel::Error,
            );
            return;
        };

        let ci_max_wait = self
            .config
            .as_ref()
            .map(|c| Duration::from_secs(c.gates.ci_max_wait_secs))
            .unwrap_or(Duration::from_secs(1800));

        let auto_fix_enabled = self.flags.is_enabled(crate::flags::Flag::CiAutoFix);
        let max_retries = self
            .config
            .as_ref()
            .map(|c| c.gates.ci_auto_fix.max_retries)
            .unwrap_or(3);

        let mut completed_indices = Vec::new();
        // Collect fix requests to process after the loop (avoids borrow conflict)
        let mut fix_requests: Vec<crate::provider::github::ci::CiFixRequest> = Vec::new();
        let mut detail_updates: Vec<(u64, Vec<CheckRun>)> = Vec::new();
        let mut merged: Vec<(u64, MergeResult)> = Vec::new();

        for (i, check) in self.ci_poller.pending_pr_checks.iter_mut().enumerate() {
            check.check_count += 1;

            // Timeout check
            if check.created_at.elapsed() > ci_max_wait {
                self.activity_log.push_simple(
                    format!("PR #{}", check.pr_number),
                    format!(
                        "CI timed out after {}s",
                        check.created_at.elapsed().as_secs()
                    ),
                    LogLevel::Error,
                );
                completed_indices.push(i);
                continue;
            }

            // If awaiting a fix session's CI re-run, handle separately
            if check.awaiting_fix_ci {
                let status = provider.ci_status_for_pr(check.pr_number).await;
                match status {
                    Ok(CiStatus::Pending) => {
                        // Fix was pushed, CI is re-running. Reset flag.
                        check.awaiting_fix_ci = false;
                    }
                    Ok(CiStatus::Passed) => {
                        check.awaiting_fix_ci = false;
                        if let Some(m) = self.pool.find_by_issue_mut(check.issue_number) {
                            m.session.ci_passed = true; // #1757: the stepper's CI step
                        }
                        self.activity_log.push_simple(
                            format!("PR #{}", check.pr_number),
                            format!("CI passed after {} fix attempt(s)", check.fix_attempt),
                            LogLevel::Info,
                        );
                        self.notifications.notify(
                            crate::notifications::types::InterruptLevel::Info,
                            &format!("PR #{}", check.pr_number),
                            "CI checks passed after auto-fix",
                        );
                        completed_indices.push(i);
                    }
                    Ok(CiStatus::Failed { .. }) => {
                        // Still showing old failure or fix didn't push yet. Keep waiting.
                    }
                    _ => {}
                }
                continue;
            }

            let status = provider.ci_status_for_pr(check.pr_number).await;
            match status {
                Ok(CiStatus::Passed) => {
                    if let Some(m) = self.pool.find_by_issue_mut(check.issue_number) {
                        m.session.ci_passed = true; // #1757: the stepper's CI step
                    }
                    self.activity_log.push_simple(
                        format!("PR #{}", check.pr_number),
                        "CI passed".into(),
                        LogLevel::Info,
                    );
                    self.notifications.notify(
                        crate::notifications::types::InterruptLevel::Info,
                        &format!("PR #{}", check.pr_number),
                        "CI checks passed",
                    );
                    completed_indices.push(i);

                    // Auto-merge if configured
                    if let Some(ref config) = self.config
                        && config.github.auto_merge
                    {
                        let result = provider
                            .merge_pr(check.pr_number, config.github.merge_method.clone())
                            .await;
                        let outcome = match result {
                            Ok(()) => MergeResult::Merged,
                            Err(_) => MergeResult::Failed,
                        };
                        merged.push((check.pr_number, outcome));
                        match result {
                            Ok(()) => {
                                self.activity_log.push_simple(
                                    format!("PR #{}", check.pr_number),
                                    "Auto-merged".into(),
                                    LogLevel::Info,
                                );
                            }
                            Err(e) => {
                                self.activity_log.push_simple(
                                    format!("PR #{}", check.pr_number),
                                    format!("Auto-merge failed: {}", e),
                                    LogLevel::Error,
                                );
                            }
                        }
                    }
                }
                Ok(CiStatus::Failed { summary }) => {
                    use crate::provider::github::ci::{
                        CiFixRequest, CiPollAction, decide_ci_action,
                    };
                    if let Ok(details) = provider.ci_check_runs_for_pr(check.pr_number).await {
                        detail_updates.push((check.pr_number, details));
                    }

                    let action = if auto_fix_enabled {
                        decide_ci_action(check, max_retries, &summary)
                    } else {
                        CiPollAction::Abandon
                    };

                    match action {
                        CiPollAction::SpawnFix { .. } => {
                            match provider.ci_logs_for_check(&check.branch).await {
                                Ok(failure_log) => {
                                    self.activity_log.push_simple(
                                        format!("PR #{}", check.pr_number),
                                        format!(
                                            "CI failed (attempt {}/{}), spawning fix session",
                                            check.fix_attempt + 1,
                                            max_retries
                                        ),
                                        LogLevel::Warn,
                                    );
                                    fix_requests.push(CiFixRequest {
                                        pr_number: check.pr_number,
                                        issue_number: check.issue_number,
                                        branch: check.branch.clone(),
                                        attempt: check.fix_attempt + 1,
                                        failure_log,
                                    });
                                    check.fix_attempt += 1;
                                    check.awaiting_fix_ci = true;
                                }
                                Err(e) => {
                                    self.activity_log.push_simple(
                                        format!("PR #{}", check.pr_number),
                                        format!("CI failed, could not fetch log: {}", e),
                                        LogLevel::Error,
                                    );
                                    completed_indices.push(i);
                                }
                            }
                        }
                        CiPollAction::Abandon => {
                            self.activity_log.push_simple(
                                format!("PR #{}", check.pr_number),
                                if auto_fix_enabled {
                                    format!(
                                        "CI failed after {} fix attempts: {}",
                                        check.fix_attempt, summary
                                    )
                                } else {
                                    format!("CI failed: {}", summary)
                                },
                                LogLevel::Error,
                            );
                            self.notifications.notify(
                                crate::notifications::types::InterruptLevel::Critical,
                                &format!("PR #{} CI failed", check.pr_number),
                                &summary,
                            );
                            completed_indices.push(i);
                        }
                        CiPollAction::Wait => {} // awaiting_fix_ci handled above
                    }
                }
                Ok(CiStatus::NoneConfigured) => {
                    self.activity_log.push_simple(
                        format!("PR #{}", check.pr_number),
                        "No CI checks configured".into(),
                        LogLevel::Info,
                    );
                    completed_indices.push(i);
                }
                Ok(CiStatus::Pending) => {
                    if let Ok(details) = provider.ci_check_runs_for_pr(check.pr_number).await {
                        detail_updates.push((check.pr_number, details));
                    }
                }
                Err(e) => {
                    self.activity_log.push_simple(
                        format!("PR #{}", check.pr_number),
                        format!("CI check error: {}", e),
                        LogLevel::Error,
                    );
                    // Don't remove — will retry next poll
                }
            }
        }

        // Spawn fix sessions after the loop to avoid borrow conflicts
        for req in fix_requests {
            self.spawn_ci_fix_session(
                req.pr_number,
                req.issue_number,
                req.branch,
                req.attempt,
                &req.failure_log,
            );
        }

        // Update CI check details for TUI display
        for (pr_number, details) in detail_updates {
            self.ci_poller.ci_check_details.insert(pr_number, details);
        }

        for (pr_number, result) in merged {
            self.ci_poller.run_ledgers.record_merge(pr_number, result);
        }

        // Remove completed checks
        completed_indices.sort_unstable();
        self.ci_poller.remove_completed(&completed_indices);
        self.github_client = Some(provider);
    }
}

#[cfg(test)]
#[path = "ci_polling_app_tests.rs"]
mod app_tests;

#[path = "ci_polling_ledger.rs"]
mod ledger;
pub use ledger::RunLedgers;

#[cfg(test)]
#[path = "ledger_merge_tests.rs"]
mod ledger_merge_tests;
