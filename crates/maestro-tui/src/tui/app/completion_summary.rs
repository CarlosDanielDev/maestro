use super::App;
use super::helpers::session_label;
use super::types::{CompletionSessionLine, CompletionSummaryData, GateFailureInfo, TuiCommand};
use crate::session::cost_total::cost_is_unknown;
use crate::session::types::SessionStatus;
use crate::tui::activity_log::LogLevel;
use crate::util::truncate_with_ellipsis;

fn pr_link(repo: &str, pr_number: u64) -> String {
    if repo.is_empty() {
        format!("#{pr_number}")
    } else {
        format!("https://github.com/{repo}/pull/{pr_number}")
    }
}

impl App {
    pub fn build_completion_summary(&self) -> CompletionSummaryData {
        use std::collections::HashMap;

        let sessions = self.pool.all_sessions();
        let mut lines = Vec::new();
        let mut total_cost = 0.0;

        let pr_map: HashMap<u64, u64> = self
            .ci_poller
            .pending_pr_checks
            .iter()
            .map(|p| (p.issue_number, p.pr_number))
            .collect();

        let repo = self
            .config
            .as_ref()
            .map(|c| c.project.repo.clone())
            .unwrap_or_default();

        for s in &sessions {
            total_cost += s.cost_usd;

            // `pr_number` is permanent; the CI watch list drops a PR once
            // its checks finish.
            let pr_num = s
                .pr_number
                .or_else(|| s.issue_number.and_then(|iss| pr_map.get(&iss).copied()))
                .or_else(|| s.ci_fix_context.as_ref().map(|ctx| ctx.pr_number));
            let pr_link = pr_num.map_or_else(String::new, |n| pr_link(&repo, n));

            let error_summary = if s.status == SessionStatus::Errored {
                s.activity_log
                    .iter()
                    .rev()
                    .find(|e| e.message.starts_with("Error:") || e.message.starts_with("E:"))
                    .or_else(|| s.activity_log.last())
                    .map(|e| truncate_with_ellipsis(&e.message, 77))
                    .unwrap_or_default()
            } else if s.is_hollow_completion {
                "Hollow completion: no cost, no files, no tool calls".to_string()
            } else {
                String::new()
            };

            let gate_failures = if matches!(
                s.status,
                SessionStatus::NeedsReview | SessionStatus::FailedGates
            ) {
                s.gate_results
                    .iter()
                    .filter(|r| !r.passed)
                    .map(|r| GateFailureInfo {
                        gate: r.gate.clone(),
                        message: truncate_with_ellipsis(&r.message, 100),
                    })
                    .collect()
            } else {
                Vec::new()
            };

            lines.push(CompletionSessionLine {
                session_id: s.id,
                label: session_label(s),
                status: s.status,
                cost_usd: s.cost_usd,
                cost_unknown: cost_is_unknown(s),
                elapsed: s.elapsed_display(),
                pr_link,
                error_summary,
                gate_failures,
                worktree_path: s.worktree_path.clone(),
                issue_number: s.issue_number,
                model: s.model.clone(),
                agent_id: s.agent_id.clone(),
            });
        }

        CompletionSummaryData {
            session_count: sessions.len(),
            total_cost_usd: total_cost,
            sessions: lines,
            suggestions: Vec::new(),
            selected_suggestion: 0,
        }
    }

    /// Record the PR an issue's session opened on the session itself.
    /// The PR arrives after the summary opens (the completion job runs
    /// after COMPLETED), so an open summary line is updated too.
    pub(crate) fn set_session_pr(&mut self, issue_number: u64, pr_number: u64) {
        let Some(managed) = self.pool.find_by_issue_mut(issue_number) else {
            return;
        };
        managed.session.pr_number = Some(pr_number);
        let session_id = managed.session.id;
        let repo = self
            .config
            .as_ref()
            .map(|c| c.project.repo.clone())
            .unwrap_or_default();
        if let Some(line) = self
            .completion_summary
            .as_mut()
            .and_then(|s| s.sessions.iter_mut().find(|l| l.session_id == session_id))
        {
            line.pr_link = pr_link(&repo, pr_number);
        }
    }

    /// Populate the session-summary overlay state and navigate to it.
    /// Used by both the F2 F-key handler and the `S`-key overview
    /// shortcut — keep the two entry points in sync by funnelling
    /// through this helper.
    pub fn open_session_summary(&mut self) {
        let summary = self.build_completion_summary();
        self.completion_summary = Some(summary);
        self.session_summary_state = Some(crate::tui::app::types::SessionSummaryState::default());
        self.navigate_to(crate::tui::app::TuiMode::SessionSummary);
    }

    /// Build the completion-summary overlay and navigate to its mode.
    /// Funnels every production entry site (event-loop `all_done` tick,
    /// continuous-mode end, queue-executor finish) so the prior
    /// `tui_mode` lands on `nav_stack`. Pressing `Esc`/`Enter`/`[s]`
    /// from the modal pops back to where the user was, instead of
    /// falling through to ConfirmExit. Added 2026-05-23.
    pub fn open_completion_summary(&mut self) {
        let summary = self.build_completion_summary();
        self.completion_summary = Some(summary);
        // #1158: an open "Exit anyway?" keeps the focus, so the user's `y`
        // still quits. The summary goes under the dialog; `n` lands on it.
        if self.tui_mode == crate::tui::app::TuiMode::ConfirmExit {
            self.nav_stack
                .push(crate::tui::app::TuiMode::CompletionSummary);
            return;
        }
        self.navigate_to(crate::tui::app::TuiMode::CompletionSummary);
    }

    /// Mark the completion summary as dismissed and snapshot the current
    /// pool size. The gate in `tui::mod::run` clears
    /// `completion_summary_dismissed` automatically once `total_count`
    /// grows beyond `completion_summary_baseline_total`, so subsequent
    /// sessions reopen the modal even when their arrival path does not
    /// run through `add_session` (fixes #865).
    pub fn dismiss_completion_summary(&mut self) {
        self.completion_summary = None;
        self.completion_summary_dismissed = true;
        self.completion_summary_baseline_total = self.pool.total_count();
    }

    /// Transition from CompletionSummary to Dashboard mode.
    pub fn transition_to_dashboard(&mut self) {
        let all = self.pool.all_sessions();

        // Save session state. Apply the persisted-history cap from
        // `[sessions].session_history_cap` (default 10, 0 = disabled)
        // so the on-disk record doesn't grow unboundedly and the user
        // can opt out of restart-time cost continuity.
        self.state.sessions = all.iter().copied().cloned().collect();
        let cap = self
            .config
            .as_ref()
            .map(|c| c.sessions.session_history_cap)
            .unwrap_or(10);
        self.state.cap_session_history(cap);
        self.state.last_updated = Some(chrono::Utc::now());
        if let Err(e) = self.store.save(&self.state) {
            let message = e.to_string();
            self.activity_log.push_simple(
                "State".into(),
                format!("Failed to save persisted state: {}", message),
                LogLevel::Error,
            );
            self.notifications.notify(
                crate::notifications::types::InterruptLevel::Critical,
                "State save failed",
                &message,
            );
        }

        // Build recent sessions for the home screen
        let recent: Vec<crate::tui::screens::home::SessionSummary> = all
            .iter()
            .rev()
            .take(10)
            .map(|s| crate::tui::screens::home::SessionSummary {
                issue_number: s.issue_number.unwrap_or(0),
                title: s
                    .issue_title
                    .clone()
                    .unwrap_or_else(|| s.last_message.clone()),
                status: s.status.label().to_string(),
                cost_usd: s.cost_usd,
            })
            .collect();

        // Initialize home screen if needed (cmd_run path has no home_screen)
        if self.screen_state.home_screen.is_none() {
            let project_info = crate::tui::screens::home::ProjectInfo {
                repo: self
                    .config
                    .as_ref()
                    .map(|c| c.project.repo.clone())
                    .unwrap_or_else(|| "unknown".to_string()),
                branch: std::process::Command::new("git")
                    .args(["branch", "--show-current"])
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                username: None,
            };
            self.screen_state.home_screen = Some(crate::tui::screens::HomeScreen::new(
                project_info,
                recent,
                Vec::new(),
            ));
        } else if let Some(ref mut screen) = self.screen_state.home_screen {
            screen.recent_sessions = recent;
        }

        // Clear completion summary and stale screen state, then switch to dashboard
        self.dismiss_completion_summary();
        self.screen_state.issue_browser_screen = None;
        if let Some(ref mut screen) = self.screen_state.home_screen {
            screen.start_loading_suggestions();
        }
        self.pending_commands.push(TuiCommand::FetchSuggestionData);
        // Push Dashboard onto the nav stack instead of clearing it — `Esc`
        // from the dashboard then pops back to the screen the user was on
        // before the completion modal opened, instead of jumping straight
        // to ConfirmExit (the previous `navigate_to_root` behavior wiped
        // navigation history every time the user pressed `[d] Dashboard`
        // from the Session Complete modal — 2026-05-22 UX fix).
        self.navigate_to(crate::tui::app::TuiMode::Dashboard);
    }
}

#[cfg(test)]
#[path = "completion_summary_actions_tests.rs"]
mod actions_tests;
#[cfg(test)]
#[path = "completion_summary_conflicts_tests.rs"]
mod conflicts_tests;
#[cfg(test)]
#[path = "completion_summary_core_tests.rs"]
mod core_tests;
#[cfg(test)]
#[path = "completion_summary_lines_tests.rs"]
mod lines_tests;
