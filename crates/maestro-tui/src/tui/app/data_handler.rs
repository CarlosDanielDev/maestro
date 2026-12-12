use super::App;
use super::types::TuiDataEvent;
use crate::prd::model::{MergeReport, Prd};
use crate::prd::sync::PrdSyncResult;
use crate::session::types::{Session, SessionModeConfig};
use crate::tui::activity_log::LogLevel;
use crate::tui::screens::milestone::MilestoneEntry;

/// Render a `MergeReport` as a one-line activity-log suffix, prefixed
/// with the source identifier. Returns `None` when nothing was added so
/// the caller can omit the noise.
pub(crate) fn format_merge_summary(
    report: &MergeReport,
    source_id: &str,
    source_label: &str,
) -> Option<String> {
    if report.is_no_op() {
        return None;
    }
    let mut parts = Vec::new();
    if report.filled_vision {
        parts.push("vision".to_string());
    }
    if report.added_goals > 0 {
        parts.push(format!("{} goal(s)", report.added_goals));
    }
    if report.added_non_goals > 0 {
        parts.push(format!("{} non-goal(s)", report.added_non_goals));
    }
    if report.added_stakeholders > 0 {
        parts.push(format!("{} stakeholder(s)", report.added_stakeholders));
    }
    Some(format!(
        "ingested from {source_id} ({source_label}): {}",
        parts.join(", ")
    ))
}

fn fold_ingest_into_prd(prd_slot: &mut Option<Prd>, sync: &PrdSyncResult) -> Option<String> {
    let report = sync.ingested.as_ref()?;
    let prd = prd_slot.as_mut()?;
    let merge = prd.merge_ingested(&report.ingested);
    format_merge_summary(
        &merge,
        &format!("#{}", report.issue_number),
        report.source_label,
    )
}

impl App {
    /// Resolve model and mode from config and issue labels.
    pub(crate) fn resolve_model_and_mode(
        &self,
        labels: &[String],
        agent_id: Option<&str>,
    ) -> (String, String, Option<SessionModeConfig>) {
        let model = agent_id
            .and_then(|id| {
                self.config
                    .as_ref()
                    .and_then(|c| c.resolve_agent(Some(id)).ok())
                    .and_then(|resolved| resolved.config.model)
            })
            .unwrap_or_else(|| self.session_config.default_model.clone());
        let default_mode = self.session_config.default_mode.clone();
        let (mode, mode_config) =
            crate::modes::resolve_mode_for_labels(labels, &default_mode, self.config.as_ref());
        (model, mode, mode_config)
    }

    /// Build a prompt from issue + optional custom instructions.
    /// `interactive` picks the Chat notice (a human can answer) over the
    /// unattended one (#1758).
    fn build_issue_prompt_with_custom(
        &self,
        gh_issue: &crate::provider::types::Issue,
        custom_prompt: &Option<String>,
        interactive: bool,
    ) -> String {
        use crate::prompts::PromptBuilder;
        let base = match (self.config.as_ref(), interactive) {
            (Some(c), false) => PromptBuilder::build_issue_prompt(gh_issue, c),
            (Some(c), true) => PromptBuilder::build_interaction_prompt(gh_issue, c),
            (None, false) => gh_issue.unattended_prompt(),
            (None, true) => gh_issue.interactive_prompt(),
        };
        match custom_prompt {
            Some(cp) if !cp.trim().is_empty() => {
                format!("{}\n\n## Additional Instructions\n\n{}", base, cp.trim())
            }
            _ => base,
        }
    }

    /// Look up an issue by number: the fetch cache first, then the loaded
    /// issue-browser list. Returns `None` when neither holds it.
    pub(crate) fn lookup_issue(&self, issue_number: u64) -> Option<&crate::provider::types::Issue> {
        self.state.issue_cache.get(&issue_number).or_else(|| {
            self.screen_state
                .issue_browser_screen
                .as_ref()
                .and_then(|b| b.issues.iter().find(|i| i.number == issue_number))
        })
    }

    /// Build the first-turn prompt for an interactive launch (#946) using the
    /// same assembly as a one-shot: `build_issue_prompt_with_custom` (issue
    /// title + body + acceptance criteria) followed by the system-prompt
    /// appendix (mode + guardrails + knowledge). Returns `None` when the issue
    /// is not yet cached/loaded — the caller decides how to fall back.
    pub(crate) fn build_interaction_launch_prompt(
        &self,
        issue_number: u64,
        custom_prompt: &Option<String>,
    ) -> Option<String> {
        let issue = self.lookup_issue(issue_number)?;
        let (_model, _mode, mode_config) =
            self.resolve_model_and_mode(&issue.labels, Some(&self.selected_agent_id()));
        let body = self.build_issue_prompt_with_custom(issue, custom_prompt, true);
        Some(match self.pool.interaction_appendix(mode_config.as_ref()) {
            Some(appendix) => format!("{body}\n\n{appendix}"),
            None => body,
        })
    }

    /// Process a data event from a background fetch task.
    pub fn handle_data_event(&mut self, evt: TuiDataEvent) {
        match evt {
            TuiDataEvent::CodeHealthScanned(result) => self.finish_code_health(result),
            TuiDataEvent::FleetScanRows { scan_id, rows } => {
                if let Some(board) = self.screen_state.fleet_board_screen.as_mut() {
                    board.apply_scan_rows(scan_id, rows);
                }
            }
            TuiDataEvent::FleetScanDone { scan_id } => {
                if let Some(board) = self.screen_state.fleet_board_screen.as_mut() {
                    board.finish_scan(scan_id);
                }
            }
            TuiDataEvent::Issues(Ok(issues)) => {
                self.note_gh_auth_ok();
                // Mirror the fetched list into the Team Wizard's
                // issue_metas cache so the IssuePicker autocomplete
                // (#876) has data. Mirror on every Issues fetch (cheap
                // — Vec<Issue> -> HashMap copy) so navigating back into
                // the wizard always sees the freshest open-issue list.
                let warmed = if let Some(ref mut screen) = self.screen_state.team_wizard_screen {
                    // #1290: blockers come from each body's `## Blocked By`,
                    // read the way Milestones reads them; a blocker this
                    // fetch did not return stays unknown, so the Launch plan
                    // holds its issue.
                    let mut metas = std::collections::HashMap::new();
                    for issue in &issues {
                        metas.insert(
                            issue.number,
                            crate::tui::screens::milestone_plan::meta(issue),
                        );
                    }
                    let count = metas.len();
                    screen.apply_issue_metas(metas);
                    Some(count)
                } else {
                    None
                };
                if let Some(count) = warmed {
                    self.activity_log.push_simple(
                        "TeamWizard".into(),
                        format!(
                            "Issue cache warmed: {} issue(s) available for autocomplete",
                            count
                        ),
                        LogLevel::Info,
                    );
                }
                if let Some(ref mut screen) = self.screen_state.issue_browser_screen {
                    screen.set_issues(issues);
                }
            }
            TuiDataEvent::Issues(Err(e)) => {
                self.check_gh_auth_error(&e);
                self.activity_log.push_simple(
                    "Issues".into(),
                    format!("Failed to fetch issues: {}", e),
                    LogLevel::Error,
                );
                if let Some(ref mut screen) = self.screen_state.issue_browser_screen {
                    screen.loading = false;
                }
            }
            TuiDataEvent::Milestones(Ok(entries)) => {
                self.note_gh_auth_ok();
                if matches!(self.tui_mode, crate::tui::app::TuiMode::MilestoneHealth)
                    && let Some(ref mut screen) = self.screen_state.milestone_health_screen
                {
                    let milestones: Vec<_> = (entries.milestones.iter())
                        .map(|(m, _)| m.clone())
                        .collect();
                    if let Some(cmd) = screen.apply_milestones_loaded(Ok(milestones)) {
                        self.pending_commands.push(cmd);
                    }
                }
                // #1269: every fetched issue enters the cache, so the Run
                // queue and the queue review read real bodies (file scope,
                // Blocked By) instead of "unknown scope".
                if !entries.skipped.is_empty() {
                    // #1269: past the lookup cap; their issues stay held.
                    self.activity_log.push_simple(
                        "Milestones".into(),
                        format!(
                            "{} blocker(s) not looked up (cap {}); their issues stay held as not fetched",
                            entries.skipped.len(),
                            crate::tui::screens::milestone_plan::LOOKUP_CAP,
                        ),
                        LogLevel::Warn,
                    );
                }
                let listed = entries
                    .milestones
                    .iter()
                    .flat_map(|(_, r)| r.iter().flatten());
                // Fresh lists last, so they win over a looked-up blocker.
                for issue in entries.blockers.iter().chain(listed) {
                    self.state.issue_cache.insert(issue.number, issue.clone());
                }
                let live = crate::tui::screens::run_queue::live_claims(self);
                if let Some(ref mut screen) = self.screen_state.milestone_screen {
                    let cap = (self.config.as_ref()).map_or(0.0, |c| c.budget.per_session_usd);
                    let mut failed = std::collections::HashMap::new();
                    let milestones = (entries.milestones.into_iter())
                        .map(|(ms, r)| {
                            let issues = r.unwrap_or_else(|e| {
                                failed.insert(ms.number, e);
                                Vec::new()
                            });
                            MilestoneEntry::from((ms, issues))
                        })
                        .collect();
                    screen.set_claimed(live);
                    screen.set_milestones(milestones, entries.blockers, failed, cap);
                    screen.loading = false;
                }
            }
            TuiDataEvent::Milestones(Err(e)) => {
                self.check_gh_auth_error(&e);
                self.activity_log.push_simple(
                    "Milestones".into(),
                    format!("Failed to fetch milestones: {}", e),
                    LogLevel::Error,
                );
                if matches!(self.tui_mode, crate::tui::app::TuiMode::MilestoneHealth)
                    && let Some(ref mut screen) = self.screen_state.milestone_health_screen
                {
                    let _ = screen
                        .apply_milestones_loaded(Err(anyhow::anyhow!("milestones fetch failed")));
                }
                if let Some(ref mut screen) = self.screen_state.milestone_screen {
                    screen.loading = false;
                }
            }
            TuiDataEvent::Issue(Ok(gh_issue), custom_prompt, agent_id) => {
                let agent_id = agent_id.unwrap_or_else(|| self.selected_agent_id());
                let (model, issue_mode, mode_config) =
                    self.resolve_model_and_mode(&gh_issue.labels, Some(&agent_id));
                let prompt = self.build_issue_prompt_with_custom(&gh_issue, &custom_prompt, false);
                let user_text = crate::session::role::user_text_from_issue(
                    &gh_issue.title,
                    &gh_issue.body,
                    custom_prompt.as_deref(),
                );
                let issue_number = gh_issue.number;
                let mut session = Session::new(prompt, model, issue_mode, Some(issue_number), None)
                    .with_role_from_user_text(None, &user_text)
                    .with_mode_config(mode_config)
                    .with_agent_id(Some(agent_id));
                session.issue_title = Some(gh_issue.title.clone());
                self.state.issue_cache.insert(issue_number, gh_issue);
                self.pending_session_launches.push(session);
            }
            TuiDataEvent::Issue(Err(e), _, _) => {
                self.activity_log.push_simple(
                    "Session".into(),
                    format!("Failed to fetch issue: {}", e),
                    LogLevel::Error,
                );
                self.fail_queue_fetch(&e);
            }
            TuiDataEvent::SuggestionData(Ok(payload)) => {
                let active = self.pool.active_count();
                let total = self.pool.total_count();
                let suggestions = crate::tui::screens::home::Suggestion::build_suggestions(
                    payload.ready_issue_count,
                    payload.failed_issue_count,
                    &payload.milestones,
                    active,
                );
                let milestone_active = payload.milestones.first().map(|(t, c, tot)| {
                    crate::tui::screens::home::MilestoneStats {
                        title: t.clone(),
                        closed: *c,
                        total: *tot,
                    }
                });
                let stats = crate::tui::screens::home::ProjectStats {
                    loaded: true,
                    issues_open: payload.open_issue_count,
                    issues_closed: payload.closed_issue_count,
                    milestone_active,
                    sessions_active: active,
                    sessions_total: total,
                    minimax_forced_count: self.minimax_forced_count_5h,
                };
                if let Some(ref mut screen) = self.screen_state.home_screen {
                    screen.set_suggestions(suggestions);
                    screen.set_stats(stats);
                }
            }
            TuiDataEvent::SuggestionData(Err(e)) => {
                self.activity_log.push_simple(
                    "GitHub".into(),
                    format!("Failed to fetch suggestion data: {}", e),
                    LogLevel::Error,
                );
            }
            // #1267: a check that lands while queued keeps the upgrade queued.
            TuiDataEvent::VersionCheckResult(Some(info))
                if matches!(self.upgrade_state, crate::updater::UpgradeState::Queued(_)) =>
            {
                self.activity_log.push_simple(
                    "UPDATE".into(),
                    "Update check: the upgrade stays queued until the fleet is idle.".into(),
                    LogLevel::Info,
                );
                self.upgrade_state = crate::updater::UpgradeState::Queued(info);
            }
            TuiDataEvent::VersionCheckResult(Some(info)) => {
                self.activity_log.push_simple(
                    "UPDATE".into(),
                    // #1257: the version shows once, in the status bar chip.
                    "Update available: press u to upgrade.".into(),
                    LogLevel::Info,
                );
                self.upgrade_state = crate::updater::UpgradeState::Available(info);
            }
            TuiDataEvent::VersionCheckResult(None) => {
                self.activity_log.push_simple(
                    "UPDATE".into(),
                    "Already on the latest version.".into(),
                    LogLevel::Info,
                );
            }
            TuiDataEvent::UpgradeResult(Ok(backup_path)) => {
                if let crate::updater::UpgradeState::Downloading { version } = &self.upgrade_state {
                    self.upgrade_state = crate::updater::UpgradeState::ReadyToRestart {
                        version: version.clone(),
                        backup_path,
                    };
                    self.activity_log.push_simple(
                        "UPDATE".into(),
                        "Update successful — please restart maestro to apply changes.".into(),
                        LogLevel::Info,
                    );
                }
            }
            TuiDataEvent::UpgradeResult(Err(msg)) => {
                self.upgrade_state = crate::updater::UpgradeState::Failed(msg);
            }
            TuiDataEvent::AdaptScanResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(profile) => {
                            if let Some(cmd) = screen.complete_scan(*profile) {
                                self.pending_commands.push(cmd);
                            }
                        }
                        Err(e) => {
                            screen.set_error(
                                crate::tui::screens::adapt::AdaptStep::Scanning,
                                format!("{}", e),
                            );
                        }
                    }
                }
            }
            TuiDataEvent::AdaptAnalyzeResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(report) => {
                            if let Some(cmd) = screen.complete_analyze(report) {
                                self.pending_commands.push(cmd);
                            }
                        }
                        Err(e) => {
                            screen.set_error(
                                crate::tui::screens::adapt::AdaptStep::Analyzing,
                                format!("{}", e),
                            );
                        }
                    }
                }
            }
            TuiDataEvent::AdaptConsolidateResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(prd_content) => {
                            if let Some(cmd) = screen.complete_consolidate(prd_content) {
                                self.pending_commands.push(cmd);
                            }
                        }
                        Err(e) => {
                            screen.set_error(
                                crate::tui::screens::adapt::AdaptStep::Consolidating,
                                format!("{}", e),
                            );
                        }
                    }
                }
            }
            TuiDataEvent::AdaptPlanResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(plan) => {
                            if let Some(cmd) = screen.complete_plan(plan) {
                                self.pending_commands.push(cmd);
                            }
                        }
                        Err(e) => {
                            screen.set_error(
                                crate::tui::screens::adapt::AdaptStep::Planning,
                                format!("{}", e),
                            );
                        }
                    }
                }
            }
            TuiDataEvent::AdaptScaffoldResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(scaffold_result) => {
                            if let Some(cmd) = screen.complete_scaffold(scaffold_result) {
                                self.pending_commands.push(cmd);
                            }
                        }
                        Err(e) => {
                            screen.set_error(
                                crate::tui::screens::adapt::AdaptStep::Scaffolding,
                                format!("{}", e),
                            );
                        }
                    }
                }
            }
            TuiDataEvent::NetworkProbed(probe_id, result) => {
                if matches!(&result, Ok(r) if r.auth == crate::tui::screens::network::Auth::SignedIn)
                {
                    self.note_gh_auth_ok();
                }
                // A result from an earlier screen's probe is stale (#1636).
                if let Some(ref mut screen) = self.screen_state.network_screen
                    && screen.probe_id() == probe_id
                {
                    screen.set_result(result);
                }
            }
            TuiDataEvent::PullRequests(Ok(prs)) => {
                self.note_gh_auth_ok();
                let links: Vec<crate::tui::screens::pr_review::session::SessionLink> = self
                    .pool
                    .all_sessions()
                    .into_iter()
                    .filter_map(|s| {
                        Some(crate::tui::screens::pr_review::session::SessionLink {
                            issue_number: s.issue_number?,
                            pr_number: s.pr_number,
                            model: s.model.clone(),
                            cost_usd: s.cost_usd,
                            worktree: s.worktree_path.clone(),
                        })
                    })
                    .collect();
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    screen.set_sessions(links);
                    screen.set_prs(prs);
                }
            }
            TuiDataEvent::PullRequests(Err(e)) => {
                self.check_gh_auth_error(&e);
                self.activity_log.push_simple(
                    "PRs".into(),
                    format!("Failed to fetch pull requests: {}", e),
                    LogLevel::Error,
                );
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    screen.set_loading_error(&format!("{}", e));
                }
            }
            TuiDataEvent::PrReviewSubmitted(Ok(())) => {
                self.note_gh_auth_ok();
                self.activity_log.push_simple(
                    "PR Review".into(),
                    "Review submitted successfully".into(),
                    LogLevel::Info,
                );
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    screen.set_done();
                }
            }
            TuiDataEvent::PrWriteFinished {
                label,
                pr_number,
                result: Ok(()),
            } => {
                self.note_gh_auth_ok();
                self.activity_log.push_simple(
                    "PR Review".into(),
                    format!("PR {label} #{pr_number} done"),
                    LogLevel::Info,
                );
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    screen.write_succeeded(label, pr_number);
                }
                self.pending_commands
                    .push(super::types::TuiCommand::FetchOpenPrs);
            }
            TuiDataEvent::PrWriteFinished {
                label,
                pr_number,
                result: Err(e),
            } => {
                self.check_gh_auth_error(&e);
                self.activity_log.push_simple(
                    "PR Review".into(),
                    format!("PR {label} #{pr_number} failed: {e}"),
                    LogLevel::Error,
                );
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    screen.write_failed(label, &format!("{e}"));
                }
            }
            TuiDataEvent::PrReviewSubmitted(Err(e)) => {
                self.check_gh_auth_error(&e);
                self.activity_log.push_simple(
                    "PR Review".into(),
                    format!("Failed to submit review: {}", e),
                    LogLevel::Error,
                );
                if let Some(ref mut screen) = self.screen_state.pr_review_screen {
                    // The POST ran, so the armed state is Working; re-arm for a retry.
                    screen.write_failed("Review", &format!("{e}"));
                    screen.set_error(&format!("{}", e));
                }
            }
            TuiDataEvent::AdaptMaterializeResult(result) => {
                if let Some(ref mut screen) = self.screen_state.adapt_screen {
                    if screen.is_cancelled() {
                        return;
                    }
                    match result {
                        Ok(mat_result) => {
                            screen.complete_materialize(mat_result);
                        }
                        // #1281: keeps what was written before the failure.
                        Err(e) => screen.fail_materialize(e),
                    }
                }
            }
            TuiDataEvent::UnifiedIssues(Ok(gh_issues), custom_prompt, agent_id, flags, images) => {
                let agent_id = agent_id.unwrap_or_else(|| self.selected_agent_id());
                let first_labels = gh_issues
                    .first()
                    .map(|i| i.labels.as_slice())
                    .unwrap_or(&[]);
                let (model, issue_mode, mode_config) =
                    self.resolve_model_and_mode(first_labels, Some(&agent_id));
                let issue_numbers: Vec<u64> = gh_issues.iter().map(|i| i.number).collect();

                let mut combined_prompt = String::from(
                    "You are working on multiple related issues in a single unified PR.\n\n",
                );
                for (i, issue) in gh_issues.iter().enumerate() {
                    if i > 0 {
                        combined_prompt.push_str("\n\n---\n\n");
                    }
                    // Chat mode (flags.1) gets the interactive notice (#1758).
                    combined_prompt
                        .push_str(&self.build_issue_prompt_with_custom(issue, &None, flags.1));
                }
                if let Some(ref cp) = custom_prompt
                    && !cp.trim().is_empty()
                {
                    combined_prompt
                        .push_str(&format!("\n\n## Additional Instructions\n\n{}", cp.trim()));
                }

                let mut user_text = gh_issues
                    .iter()
                    .map(|i| crate::session::role::user_text_from_issue(&i.title, &i.body, None))
                    .collect::<Vec<_>>()
                    .join("\n\n---\n\n");
                if let Some(cp) = custom_prompt.as_deref()
                    && !cp.trim().is_empty()
                {
                    user_text.push('\n');
                    user_text.push_str(cp.trim());
                }

                let primary_issue = issue_numbers.first().copied();
                let mut session =
                    Session::new(combined_prompt, model, issue_mode, primary_issue, None)
                        .with_role_from_user_text(None, &user_text)
                        .with_mode_config(mode_config)
                        .with_agent_id(Some(agent_id))
                        .with_image_paths(images.iter().map(std::path::PathBuf::from).collect());
                session.issue_numbers = issue_numbers;
                session.issue_title = Some(format!(
                    "Unified: {}",
                    gh_issues
                        .iter()
                        .map(|i| format!("#{}", i.number))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));

                for issue in &gh_issues {
                    self.state.issue_cache.insert(issue.number, issue.clone());
                }

                let session = super::helpers::with_launch_flags(session, flags);
                self.pending_session_launches.push(session);
            }
            TuiDataEvent::UnifiedIssues(Err(e), ..) => {
                self.activity_log.push_simple(
                    "Session".into(),
                    format!("Failed to fetch issues for unified PR: {}", e),
                    LogLevel::Error,
                );
            }
            TuiDataEvent::IssueCreated(result) => {
                if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                    screen.finish_create(result);
                }
            }
            TuiDataEvent::IssueAlreadyExists {
                number,
                state,
                title,
            } => {
                if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                    screen.finish_create_already_exists(number, state, title);
                }
            }
            TuiDataEvent::ProjectStatsLocal(result) => {
                if let Some(ref mut screen) = self.screen_state.project_stats_screen {
                    screen.apply_local(result);
                }
            }
            TuiDataEvent::ProjectStatsMilestones(result) => {
                if let Some(ref mut screen) = self.screen_state.project_stats_screen {
                    screen.apply_milestones(result);
                }
            }
            TuiDataEvent::ProjectStatsIssues(result) => {
                if let Some(ref mut screen) = self.screen_state.project_stats_screen {
                    screen.apply_issues(result);
                }
            }
            TuiDataEvent::AiPlanningResult(result) => {
                if let Some(ref mut screen) = self.screen_state.milestone_wizard_screen {
                    screen.apply_planning_result(result);
                }
            }
            TuiDataEvent::WizardDependencyIssues(result) => match result {
                Ok(issues) => {
                    if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                        screen.apply_dep_issues(issues);
                    }
                }
                Err(e) => {
                    self.activity_log.push_simple(
                        "Wizard".into(),
                        format!("Failed to fetch issues for Dependencies step: {}", e),
                        LogLevel::Error,
                    );
                    if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                        screen.apply_dep_issues(Vec::new());
                    }
                }
            },
            TuiDataEvent::AiReviewResult(result) => {
                if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                    screen.apply_ai_review(result);
                }
            }
            TuiDataEvent::AiImproveResult(result) => {
                if let Some(ref mut screen) = self.screen_state.issue_wizard_screen {
                    screen.apply_improve_result(result);
                }
            }
            TuiDataEvent::MilestonePlanCreated(result) => {
                if let Some(ref mut screen) = self.screen_state.milestone_wizard_screen {
                    screen.finish_materialization(result);
                }
            }
            TuiDataEvent::PrdSyncResult(result) => match result {
                Ok(sync) => {
                    let milestone_count = sync.timeline.len();
                    let candidate_count = sync.candidates.len();
                    self.prd_candidates = sync.candidates.clone();
                    // Pre-parse so the explore renderer doesn't re-parse
                    // markdown bodies on every frame.
                    self.prd_candidate_parsed = self
                        .prd_candidates
                        .iter()
                        .map(|c| crate::prd::ingest::parse_markdown(&c.body))
                        .collect();
                    let ingest_summary = fold_ingest_into_prd(&mut self.prd, &sync);
                    if let Some(prd) = self.prd.as_mut() {
                        prd.current_state = sync.current_state.clone();
                        prd.timeline = sync.timeline.clone();
                        prd.synced_at = Some(chrono::Utc::now());
                        if let Some(s) = self.screen_state.prd_screen.as_mut() {
                            s.dirty = true;
                            s.sync_status = crate::tui::screens::prd::PrdSyncStatus::SyncedAt(
                                std::time::Instant::now(),
                            );
                        }
                        let suffix = ingest_summary
                            .map(|s| format!(" • {s}"))
                            .unwrap_or_default();
                        let explore_hint = if candidate_count > 1 {
                            format!(" • {candidate_count} sources found, press [o] to explore")
                        } else {
                            String::new()
                        };
                        self.activity_log.push_simple(
                            "PRD".into(),
                            format!(
                                "PRD synced — {milestone_count} milestone(s){suffix}{explore_hint}"
                            ),
                            LogLevel::Info,
                        );
                    }
                }
                Err(e) => {
                    let msg = e.to_string();
                    if let Some(s) = self.screen_state.prd_screen.as_mut() {
                        s.sync_status = crate::tui::screens::prd::PrdSyncStatus::Failed {
                            at: std::time::Instant::now(),
                            message: msg.clone(),
                        };
                    }
                    self.activity_log.push_simple(
                        "PRD".into(),
                        format!("PRD sync failed: {msg}"),
                        LogLevel::Error,
                    );
                }
            },
            TuiDataEvent::RoadmapResult(result) => match result {
                Ok(entries) => {
                    if let Some(s) = self.screen_state.roadmap_screen.as_mut() {
                        s.is_loading = false;
                        s.set_entries(entries);
                    }
                }
                Err(e) => {
                    if let Some(s) = self.screen_state.roadmap_screen.as_mut() {
                        s.is_loading = false;
                    }
                    self.activity_log.push_simple(
                        "Roadmap".into(),
                        format!("Roadmap fetch failed: {e}"),
                        LogLevel::Error,
                    );
                }
            },
            TuiDataEvent::ReviewCycleResult { pr_number, result } => match result {
                Ok(report) => {
                    let count = report.concerns.len();
                    self.pending_review_report = Some(report);
                    self.concerns_cursor = 0;
                    self.activity_log.push_simple(
                        "Review".into(),
                        format!(
                            "Review for PR #{pr_number}: {count} concern(s) — ⌃K review concerns to view"
                        ),
                        LogLevel::Info,
                    );
                    // Bypass auto-disable hook (#328 AC). Auto-disable
                    // also fires when concerns exist but bypass is on so
                    // accepted-and-applied → cycle complete.
                    if self.bypass_active && count == 0 {
                        self.deactivate_bypass("review-cycle-complete");
                    }
                }
                Err(e) => self.activity_log.push_simple(
                    "Review".into(),
                    format!("Auto-review failed for PR #{pr_number}: {e}"),
                    LogLevel::Error,
                ),
            },
            TuiDataEvent::MilestoneHealthIssuesFetched(result) => {
                if let Some(ref mut screen) = self.screen_state.milestone_health_screen {
                    let cmd = screen.apply_issues_fetched(result);
                    if let Some(cmd) = cmd {
                        self.pending_commands.push(cmd);
                    }
                }
            }
            TuiDataEvent::MilestoneHealthPatched(result) => {
                if let Some(ref mut screen) = self.screen_state.milestone_health_screen {
                    screen.apply_patch_result(result);
                }
            }
            TuiDataEvent::CiErrorReviewFetched { pr_number, result } => {
                self.handle_ci_error_review_fetched(pr_number, result);
            }
            TuiDataEvent::TeamLaunchResult(summary) => {
                if let Some(ref mut screen) = self.screen_state.team_wizard_screen {
                    screen.apply_launch_result(summary);
                }
            }
            TuiDataEvent::TeamWaveStarted(wave) => {
                if let Some(ref mut screen) = self.screen_state.team_wizard_screen {
                    screen.apply_wave_started(wave);
                }
            }
            TuiDataEvent::InteractionTurnEvent {
                issue_number,
                event,
            } => {
                // Apply the streaming event to the live screen, then surface
                // any activity-log line it produced (TurnFinished) (#738).
                // Only the screen for this issue takes it (#1470).
                let action = self
                    .screen_state
                    .interaction_screen
                    .as_mut()
                    .filter(|screen| screen.is_for_issue(issue_number))
                    .map(|screen| screen.log_turn_event(&event));
                if let Some(crate::tui::screens::ScreenAction::LogActivity {
                    tag,
                    message,
                    level,
                }) = action
                {
                    self.activity_log.push_simple(tag, message, level);
                }
                // A TurnFinished may have drained a deferred terminator,
                // parking a teardown dispatch — run it off-thread (#941).
                self.spawn_pending_interaction_teardown();
            }
            TuiDataEvent::InteractionTeardownResult {
                issue_number,
                result,
            } => {
                let action = self
                    .screen_state
                    .interaction_screen
                    .as_mut()
                    .filter(|screen| screen.is_for_issue(issue_number))
                    .map(|screen| screen.apply_teardown_result(result.clone()));
                match action {
                    Some(crate::tui::screens::ScreenAction::LogActivity {
                        tag,
                        message,
                        level,
                    }) => {
                        self.activity_log.push_simple(tag, message, level);
                    }
                    _ => {
                        // Screen navigated away (or stale event): still leave
                        // a trace so the outcome is not silently dropped.
                        let activity = match result {
                            // The interaction branch (`SessionPool` names it).
                            Ok(saved) => match saved
                                .describe(&format!("maestro/issue-{issue_number}"))
                            {
                                Some(saved) => {
                                    crate::work::activity::InteractionActivity::TeardownSaved {
                                        issue: issue_number,
                                        path: std::path::PathBuf::new(),
                                        saved,
                                    }
                                }
                                None => crate::work::activity::InteractionActivity::TeardownOk {
                                    issue: issue_number,
                                    path: std::path::PathBuf::new(),
                                },
                            },
                            Err(err) => crate::work::activity::InteractionActivity::TeardownFail {
                                issue: issue_number,
                                path: std::path::PathBuf::new(),
                                error: crate::tui::screens::sanitize_for_terminal(&err),
                            },
                        };
                        self.activity_log.emit_interaction(&activity);
                    }
                }
            }
            TuiDataEvent::InteractionIssueFetched {
                issue_number,
                seed_prompt,
                result,
            } => {
                self.apply_interaction_issue_fetched(issue_number, seed_prompt, result);
            }
        }
    }

    /// Land a deferred interactive launch's issue fetch (#953). On success the
    /// real issue prompt + appendix is built and sent as the first turn; on
    /// failure the launch falls back to bare dialog text with a warning, never
    /// leaving the agent without context silently.
    fn apply_interaction_issue_fetched(
        &mut self,
        issue_number: u64,
        seed_prompt: Option<String>,
        result: anyhow::Result<crate::provider::types::Issue>,
    ) {
        let prompt = match result {
            Ok(gh_issue) => {
                let title = gh_issue.title.clone();
                self.state.issue_cache.insert(issue_number, gh_issue);
                if let Some(screen) = self.screen_state.interaction_screen.as_mut()
                    && screen.is_for_issue(issue_number)
                {
                    screen.set_issue_title(title);
                }
                // Now that the issue is cached, build the real prompt; fall back
                // to dialog text only if the build still cannot assemble one.
                self.build_interaction_launch_prompt(issue_number, &seed_prompt)
                    .or_else(|| seed_prompt.filter(|p| !p.trim().is_empty()))
            }
            Err(e) => {
                tracing::warn!("interaction issue fetch for #{issue_number} failed: {e}");
                self.activity_log.push_simple(
                    "INTERACTION".into(),
                    format!("#{issue_number} fetch failed; launching with dialog text only"),
                    LogLevel::Warn,
                );
                seed_prompt.filter(|p| !p.trim().is_empty())
            }
        };

        let Some(prompt) = prompt else {
            return;
        };
        if let Some(screen) = self.screen_state.interaction_screen.as_mut()
            && screen.is_for_issue(issue_number)
        {
            screen.seed_turn(prompt.clone());
        }
        self.pending_commands
            .push(crate::tui::app::TuiCommand::SendInteractionTurn {
                issue_number,
                prompt,
                model: self.session_config.default_model.clone(),
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::Issue;

    fn issue_with_labels(labels: &[&str]) -> Issue {
        Issue {
            number: 402,
            title: "Wire mode resolver".to_string(),
            body: String::new(),
            labels: labels.iter().map(|label| label.to_string()).collect(),
            state: "open".to_string(),
            html_url: "https://github.com/owner/repo/issues/402".to_string(),
            milestone: None,
            assignees: Vec::new(),
        }
    }

    fn issue_with_body(number: u64, title: &str, body: &str) -> Issue {
        Issue {
            number,
            title: title.to_string(),
            body: body.to_string(),
            labels: Vec::new(),
            state: "open".to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{number}"),
            milestone: None,
            assignees: Vec::new(),
        }
    }

    /// Open an interaction screen bound to `issue_number` with a cold cache,
    /// mirroring `open_interaction_session`'s deferred-launch state (#953).
    fn app_with_deferred_interaction(name: &str, issue_number: u64) -> App {
        let mut app = crate::tui::make_test_app(name);
        app.pool
            .create_interaction_session(
                issue_number,
                false,
                "opus".to_string(),
                "orchestrator".to_string(),
                None,
            )
            .expect("worktree created");
        let managed = app
            .pool
            .interactive_managed(issue_number)
            .expect("session just created");
        app.screen_state.interaction_screen =
            Some(crate::tui::screens::InteractionScreen::for_managed(managed));
        app.tui_mode = crate::tui::app::TuiMode::Interaction;
        app
    }

    fn first_interaction_turn(app: &App) -> Option<&str> {
        app.pending_commands.iter().find_map(|c| match c {
            crate::tui::app::TuiCommand::SendInteractionTurn { prompt, .. } => {
                Some(prompt.as_str())
            }
            _ => None,
        })
    }

    #[test]
    fn interaction_issue_fetched_ok_builds_real_first_turn() {
        // #953: once the deferred fetch lands, the first turn carries the real
        // issue prompt (title + acceptance criteria), not the bare dialog text.
        let mut app = app_with_deferred_interaction("issue-953-fetch-ok", 953);

        app.handle_data_event(TuiDataEvent::InteractionIssueFetched {
            issue_number: 953,
            seed_prompt: Some("focus on the parser".into()),
            result: Ok(issue_with_body(
                953,
                "Fix the scroll bug",
                "Acceptance Criteria\n- scroll works",
            )),
        });

        let prompt = first_interaction_turn(&app).expect("a first interaction turn must be queued");
        assert!(prompt.contains("Fix the scroll bug"), "carries the title");
        assert!(
            prompt.contains("Acceptance Criteria"),
            "carries the issue body / AC"
        );
        assert!(
            app.state.issue_cache.contains_key(&953),
            "the fetched issue is cached for later lookups"
        );
        // #950: the screen no longer mirrors turns — the seeded first turn is
        // proved by the queued SendInteractionTurn command above. The screen's
        // view stays empty until the pipeline writes the turn to the session
        // and the next frame projects it in.
        let screen = app.screen_state.interaction_screen.as_ref().unwrap();
        assert_eq!(screen.history_len(), 0, "the screen owns no transcript");
    }

    #[test]
    fn interaction_issue_fetched_err_falls_back_to_dialog_text() {
        // #953: a failed fetch falls back to the bare dialog text and warns,
        // rather than leaving the agent with no prompt.
        let mut app = app_with_deferred_interaction("issue-953-fetch-err", 953);

        app.handle_data_event(TuiDataEvent::InteractionIssueFetched {
            issue_number: 953,
            seed_prompt: Some("just chat with me".into()),
            result: Err(anyhow::anyhow!("network down")),
        });

        assert_eq!(
            first_interaction_turn(&app),
            Some("just chat with me"),
            "fetch failure falls back to the bare dialog text"
        );
        assert!(
            app.activity_log
                .entries()
                .iter()
                .any(|e| e.message.contains("fetch failed")),
            "a warning must be logged on fetch failure"
        );
    }

    #[test]
    fn interaction_issue_fetched_err_without_seed_sends_nothing() {
        // No dialog text + failed fetch → nothing to send; must not panic.
        let mut app = app_with_deferred_interaction("issue-953-fetch-err-empty", 953);

        app.handle_data_event(TuiDataEvent::InteractionIssueFetched {
            issue_number: 953,
            seed_prompt: None,
            result: Err(anyhow::anyhow!("network down")),
        });

        assert!(
            first_interaction_turn(&app).is_none(),
            "no prompt to fall back to → no first turn queued"
        );
    }

    #[test]
    fn issue_event_applies_labeled_vibe_mode_config() {
        let mut app = crate::tui::make_test_app("issue-402-vibe-mode");

        app.handle_data_event(TuiDataEvent::Issue(
            Ok(issue_with_labels(&["maestro:mode:vibe"])),
            None,
            None,
        ));

        let session = &app.pending_session_launches[0];
        assert_eq!(session.mode, "vibe");
        assert!(
            session
                .mode_config
                .as_ref()
                .is_some_and(|mode| mode.system_prompt.contains("vibe mode"))
        );
    }

    #[test]
    fn issue_event_uses_default_mode_when_label_absent() {
        let mut app = crate::tui::make_test_app("issue-402-default-mode");

        app.handle_data_event(TuiDataEvent::Issue(Ok(issue_with_labels(&[])), None, None));

        let session = &app.pending_session_launches[0];
        assert_eq!(session.mode, "orchestrator");
        assert!(session.mode_config.is_some());
    }

    #[test]
    fn issue_event_persists_selected_agent_id() {
        let mut app = crate::tui::make_test_app("issue-402-agent-id");

        app.handle_data_event(TuiDataEvent::Issue(
            Ok(issue_with_labels(&[])),
            None,
            Some("codex".to_string()),
        ));

        assert_eq!(
            app.pending_session_launches[0].agent_id.as_deref(),
            Some("codex")
        );
    }

    // --- lookup_issue + build_interaction_launch_prompt (#946) ---

    fn issue_numbered(number: u64, title: &str, body: &str) -> Issue {
        Issue {
            number,
            title: title.to_string(),
            body: body.to_string(),
            labels: Vec::new(),
            state: "open".to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{number}"),
            milestone: None,
            assignees: Vec::new(),
        }
    }

    #[test]
    fn lookup_issue_returns_issue_from_cache() {
        let mut app = crate::tui::make_test_app("lookup-issue-cache");
        app.state
            .issue_cache
            .insert(42, issue_numbered(42, "Cached", "body"));
        let found = app.lookup_issue(42).expect("cache hit");
        assert_eq!(found.number, 42);
        assert_eq!(found.title, "Cached");
    }

    #[test]
    fn lookup_issue_returns_issue_from_browser_list() {
        let mut app = crate::tui::make_test_app("lookup-issue-browser");
        app.screen_state.issue_browser_screen =
            Some(crate::tui::screens::IssueBrowserScreen::new(vec![
                issue_numbered(55, "Browsed", "b"),
            ]));
        let found = app.lookup_issue(55).expect("browser hit");
        assert_eq!(found.number, 55);
    }

    #[test]
    fn lookup_issue_cache_takes_priority_over_browser() {
        let mut app = crate::tui::make_test_app("lookup-issue-priority");
        app.state
            .issue_cache
            .insert(10, issue_numbered(10, "Cache version", "b"));
        app.screen_state.issue_browser_screen =
            Some(crate::tui::screens::IssueBrowserScreen::new(vec![
                issue_numbered(10, "Browser version", "b"),
            ]));
        assert_eq!(app.lookup_issue(10).unwrap().title, "Cache version");
    }

    #[test]
    fn lookup_issue_returns_none_on_miss() {
        let app = crate::tui::make_test_app("lookup-issue-miss");
        assert!(app.lookup_issue(99).is_none());
    }

    #[test]
    fn build_interaction_launch_prompt_includes_issue_title_and_number() {
        let mut app = crate::tui::make_test_app("launch-prompt-basic");
        app.state.issue_cache.insert(
            946,
            issue_numbered(
                946,
                "Build interaction launch",
                "Acceptance Criteria: carries prompt",
            ),
        );
        let p = app
            .build_interaction_launch_prompt(946, &None)
            .expect("Some when issue found");
        assert!(p.contains("946"), "must contain issue number");
        assert!(p.contains("Build interaction launch"), "must contain title");
        assert!(
            p.contains("Acceptance Criteria"),
            "must carry issue body (AC) into the prompt"
        );
    }

    #[test]
    fn build_interaction_launch_prompt_appends_custom_prompt() {
        let mut app = crate::tui::make_test_app("launch-prompt-custom");
        app.state
            .issue_cache
            .insert(946, issue_numbered(946, "Title", "body"));
        let p = app
            .build_interaction_launch_prompt(946, &Some("My extra instruction".into()))
            .unwrap();
        assert!(p.contains("My extra instruction"));
        assert!(p.contains("946"));
    }

    #[test]
    fn build_interaction_launch_prompt_appends_interaction_appendix() {
        let mut app = crate::tui::make_test_app("launch-prompt-appendix");
        app.state
            .issue_cache
            .insert(10, issue_numbered(10, "Title", "body"));
        app.pool.set_guardrail_prompt("GUARDRAIL: sentinel".into());
        let p = app.build_interaction_launch_prompt(10, &None).unwrap();
        assert!(p.contains("GUARDRAIL: sentinel"), "appendix injected");
        let idx_body = p.find("Title").unwrap();
        let idx_guardrail = p.find("GUARDRAIL: sentinel").unwrap();
        assert!(
            idx_guardrail > idx_body,
            "appendix must come after the issue prompt body"
        );
    }

    #[test]
    fn build_interaction_launch_prompt_is_attended_without_config() {
        let mut app = crate::tui::make_test_app("launch-prompt-attended");
        app.state
            .issue_cache
            .insert(1758, issue_numbered(1758, "Title", "body"));
        let p = app.build_interaction_launch_prompt(1758, &None).unwrap();
        assert!(p.contains("You are running in interactive mode."));
        assert!(!p.contains("unattended mode"));
    }

    #[test]
    fn build_interaction_launch_prompt_is_attended_with_config() {
        let mut app = crate::tui::make_test_app("launch-prompt-attended-cfg");
        app.config = Some(
            toml::from_str(
                "[project]\nrepo = \"owner/repo\"\n[sessions]\n[budget]\n[github]\n[notifications]\n",
            )
            .expect("test config parse"),
        );
        app.state
            .issue_cache
            .insert(1758, issue_numbered(1758, "Title", "body"));
        let p = app.build_interaction_launch_prompt(1758, &None).unwrap();
        assert!(p.contains("You are running in interactive mode."));
        assert!(!p.contains("unattended mode"));
    }

    #[test]
    fn issue_event_one_shot_prompt_stays_unattended() {
        let mut app = crate::tui::make_test_app("issue-event-unattended");
        app.handle_data_event(TuiDataEvent::Issue(Ok(issue_with_labels(&[])), None, None));
        let prompt = &app.pending_session_launches[0].prompt;
        assert!(prompt.contains("unattended mode"));
        assert!(!prompt.contains("interactive mode"));
    }

    fn unified_prompt(app_name: &str, interaction: bool) -> String {
        let mut app = crate::tui::make_test_app(app_name);
        app.handle_data_event(TuiDataEvent::UnifiedIssues(
            Ok(vec![
                issue_numbered(10, "A", "a"),
                issue_numbered(11, "B", "b"),
            ]),
            None,
            None,
            (true, interaction),
            vec![],
        ));
        app.pending_session_launches[0].prompt.clone()
    }

    #[test]
    fn unified_one_shot_prompt_stays_unattended() {
        let prompt = unified_prompt("unified-unattended", false);
        assert_eq!(prompt.matches("unattended mode").count(), 2);
        assert!(!prompt.contains("interactive mode"));
    }

    #[test]
    fn unified_chat_prompt_is_attended() {
        let prompt = unified_prompt("unified-attended", true);
        assert!(!prompt.contains("unattended mode"));
        assert_eq!(
            prompt
                .matches("You are running in interactive mode.")
                .count(),
            2
        );
    }

    #[test]
    fn build_interaction_launch_prompt_returns_none_when_issue_not_found() {
        let app = crate::tui::make_test_app("launch-prompt-miss");
        assert!(app.build_interaction_launch_prompt(999, &None).is_none());
    }

    #[test]
    fn build_interaction_launch_prompt_no_appendix_when_pool_empty() {
        let mut app = crate::tui::make_test_app("launch-prompt-no-appendix");
        app.state
            .issue_cache
            .insert(7, issue_numbered(7, "Title", "body"));
        let p = app.build_interaction_launch_prompt(7, &None).unwrap();
        assert!(!p.ends_with("\n\n"), "no trailing blank appendix section");
    }

    #[test]
    fn issues_event_warms_team_wizard_issue_metas_when_open() {
        use crate::orchestration::dag::IssueState;
        use crate::tui::screens::TeamWizardScreen;

        let mut app = crate::tui::make_test_app("issues-event-warms-wizard-metas");
        app.screen_state.team_wizard_screen = Some(TeamWizardScreen::new(Default::default()));

        let mut open_issue = issue_with_labels(&[]);
        open_issue.number = 805;
        let mut closed_issue = issue_with_labels(&[]);
        closed_issue.number = 700;
        closed_issue.state = "closed".to_string();

        app.handle_data_event(TuiDataEvent::Issues(Ok(vec![open_issue, closed_issue])));

        let screen = app
            .screen_state
            .team_wizard_screen
            .as_ref()
            .expect("wizard preserved");
        let metas = screen.issue_metas();
        assert_eq!(metas.len(), 2, "all fetched issues populate the cache");
        assert_eq!(metas.get(&805).map(|m| m.state), Some(IssueState::Open));
        assert_eq!(metas.get(&700).map(|m| m.state), Some(IssueState::Closed));
    }

    #[test]
    fn issues_event_replaces_team_wizard_metas_on_fetch() {
        // Each FetchIssues result replaces the wizard cache (treats the
        // fetch as authoritative). Lets the user re-enter the wizard and
        // get a freshly-warmed cache without stale issue numbers.
        use crate::orchestration::dag::{IssueMeta, IssueState};
        use crate::tui::screens::TeamWizardScreen;

        let mut app = crate::tui::make_test_app("issues-event-replaces-metas");
        let mut screen = TeamWizardScreen::new(Default::default());
        let mut pre = std::collections::HashMap::new();
        pre.insert(
            42u64,
            IssueMeta {
                number: 42,
                state: IssueState::Open,
                milestone: Some(1),
                blocked_by: vec![],
            },
        );
        screen.apply_issue_metas(pre);
        app.screen_state.team_wizard_screen = Some(screen);

        let mut fresh = issue_with_labels(&[]);
        fresh.number = 999;
        app.handle_data_event(TuiDataEvent::Issues(Ok(vec![fresh])));

        let metas = app
            .screen_state
            .team_wizard_screen
            .as_ref()
            .unwrap()
            .issue_metas();
        assert_eq!(metas.len(), 1, "fresh fetch replaces prior cache");
        assert!(!metas.contains_key(&42), "stale issue evicted");
        assert!(metas.contains_key(&999), "fresh issue present");
    }

    #[test]
    fn issues_event_emits_activity_log_when_team_wizard_open() {
        use crate::tui::screens::TeamWizardScreen;

        let mut app = crate::tui::make_test_app("issues-event-emits-log");
        app.screen_state.team_wizard_screen = Some(TeamWizardScreen::new(Default::default()));

        let issue = issue_with_labels(&[]);
        app.handle_data_event(TuiDataEvent::Issues(Ok(vec![issue])));

        let messages: Vec<String> = app
            .activity_log
            .entries()
            .iter()
            .map(|e| e.message.clone())
            .collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Issue cache warmed") && m.contains("1 issue")),
            "expected activity log entry; got {:?}",
            messages
        );
    }
}

#[cfg(test)]
mod adapt_chaining_migrated_tests {
    use crate::tui::app::*;

    fn make_app() -> crate::tui::app::App {
        crate::tui::make_test_app("maestro-tui-app-test")
    }

    mod adapt_chaining {
        use super::*;
        use crate::adapt::types::*;
        use crate::tui::screens::adapt::{AdaptScreen, AdaptStep};

        fn make_profile() -> ProjectProfile {
            ProjectProfile {
                name: "test".into(),
                root: std::path::PathBuf::from("/tmp"),
                language: ProjectLanguage::Rust,
                manifests: vec![],
                config_files: vec![],
                entry_points: vec![],
                source_stats: SourceStats {
                    total_files: 10,
                    total_lines: 500,
                    by_extension: vec![],
                },
                test_infra: TestInfraInfo {
                    has_tests: true,
                    framework: None,
                    test_directories: vec![],
                    test_file_count: 0,
                },
                ci: CiInfo {
                    provider: None,
                    config_files: vec![],
                },
                git: GitInfo {
                    is_git_repo: true,
                    default_branch: Some("main".into()),
                    remote_url: None,
                    commit_count: 10,
                    recent_contributors: vec![],
                },
                dependencies: DependencySummary::default(),
                directory_tree: String::new(),
                has_maestro_config: false,
                has_workflow_docs: false,
            }
        }

        fn make_report() -> AdaptReport {
            AdaptReport {
                summary: "Test".into(),
                modules: vec![],
                tech_debt_items: vec![],
            }
        }

        fn make_plan() -> AdaptPlan {
            AdaptPlan {
                milestones: vec![],
                maestro_toml_patch: None,
                workflow_guide: None,
            }
        }

        fn make_materialize_result() -> MaterializeResult {
            MaterializeResult {
                milestones_created: vec![],
                issues_created: vec![],
                issues_skipped: vec![],
                tech_debt_issue: None,
                dry_run: false,
            }
        }

        /// #1281: a Full run (the default is Plan · dry run, which ends at
        /// the plan) whose cache goes to a temp dir, never the repo.
        fn app_with_adapt_screen() -> App {
            let mut app = make_app();
            let mut screen = AdaptScreen::new();
            screen.step = AdaptStep::Scanning;
            crate::tui::screens::adapt::StopAfter::Full.apply(&mut screen.config);
            let root = std::env::temp_dir().join("maestro-adapt-data-handler-tests");
            std::fs::create_dir_all(&root).unwrap();
            screen.config.path = root.display().to_string();
            app.screen_state.adapt_screen = Some(screen);
            app
        }

        /// #1281: the Review step's ⏎ ⏎, as the user presses it.
        fn press_review_write(app: &mut App) -> crate::tui::screens::ScreenAction {
            use crate::tui::screens::Screen;
            let screen = app.screen_state.adapt_screen.as_mut().unwrap();
            let enter =
                crate::tui::screens::test_helpers::key_event(crossterm::event::KeyCode::Enter);
            let mode = crate::tui::navigation::InputMode::Normal;
            let first = screen.handle_input(&enter, mode);
            assert_eq!(
                first,
                crate::tui::screens::ScreenAction::None,
                "the first ⏎ only arms"
            );
            screen.handle_input(&enter, mode)
        }

        #[test]
        fn scan_ok_chains_to_analyze() {
            let mut app = app_with_adapt_screen();
            app.handle_data_event(TuiDataEvent::AdaptScanResult(Ok(Box::new(make_profile()))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Analyzing);
            assert!(screen.results.profile.is_some());
            assert_eq!(app.pending_commands.len(), 1);
            assert!(matches!(
                app.pending_commands[0],
                TuiCommand::RunAdaptAnalyze(_, _)
            ));
        }

        #[test]
        fn scan_ok_with_scan_only_completes() {
            let mut app = app_with_adapt_screen();
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .config
                .scan_only = true;

            app.handle_data_event(TuiDataEvent::AdaptScanResult(Ok(Box::new(make_profile()))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Complete);
            assert!(app.pending_commands.is_empty());
        }

        #[test]
        fn scan_err_sets_failed() {
            let mut app = app_with_adapt_screen();
            app.handle_data_event(TuiDataEvent::AdaptScanResult(Err(anyhow::anyhow!(
                "scan failed"
            ))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Failed);
            assert_eq!(screen.error.as_ref().unwrap().phase, AdaptStep::Scanning);
        }

        #[test]
        fn analyze_ok_chains_to_consolidate() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Analyzing;
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .set_scan_result(make_profile());

            app.handle_data_event(TuiDataEvent::AdaptAnalyzeResult(Ok(make_report())));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Consolidating);
            assert!(screen.results.report.is_some());
            assert_eq!(app.pending_commands.len(), 1);
            assert!(matches!(
                app.pending_commands[0],
                TuiCommand::RunAdaptConsolidate(_, _, _)
            ));
        }

        #[test]
        fn analyze_ok_with_no_issues_completes() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Analyzing;
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .config
                .no_issues = true;

            app.handle_data_event(TuiDataEvent::AdaptAnalyzeResult(Ok(make_report())));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Complete);
            assert!(app.pending_commands.is_empty());
        }

        #[test]
        fn analyze_err_sets_failed() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Analyzing;

            app.handle_data_event(TuiDataEvent::AdaptAnalyzeResult(Err(anyhow::anyhow!(
                "analyze failed"
            ))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Failed);
            assert_eq!(screen.error.as_ref().unwrap().phase, AdaptStep::Analyzing);
        }

        #[test]
        fn plan_ok_stops_at_review_then_chains_to_scaffold() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Planning;
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .set_scan_result(make_profile());
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .set_analyze_result(make_report());

            app.handle_data_event(TuiDataEvent::AdaptPlanResult(Ok(make_plan())));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(
                screen.step,
                AdaptStep::Review,
                "#1281: no write before Review"
            );
            assert!(screen.results.plan.is_some());
            assert!(app.pending_commands.is_empty(), "nothing queued before ⏎ ⏎");

            let action = press_review_write(&mut app);
            assert!(matches!(
                action,
                crate::tui::screens::ScreenAction::StartAdaptPipeline(_)
            ));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Scaffolding,
                "dispatch queues RunAdaptScaffold from this step"
            );
        }

        #[test]
        fn plan_ok_with_dry_run_completes() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Planning;
            app.screen_state
                .adapt_screen
                .as_mut()
                .unwrap()
                .config
                .dry_run = true;

            app.handle_data_event(TuiDataEvent::AdaptPlanResult(Ok(make_plan())));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Complete);
            assert!(app.pending_commands.is_empty());
        }

        #[test]
        fn plan_err_sets_failed() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Planning;

            app.handle_data_event(TuiDataEvent::AdaptPlanResult(Err(anyhow::anyhow!(
                "plan failed"
            ))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Failed);
            assert_eq!(screen.error.as_ref().unwrap().phase, AdaptStep::Planning);
        }

        #[test]
        fn materialize_ok_completes() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Materializing;

            app.handle_data_event(TuiDataEvent::AdaptMaterializeResult(Ok(
                make_materialize_result(),
            )));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Complete);
            assert!(screen.results.materialize.is_some());
        }

        #[test]
        fn materialize_err_sets_failed() {
            let mut app = app_with_adapt_screen();
            app.screen_state.adapt_screen.as_mut().unwrap().step = AdaptStep::Materializing;

            app.handle_data_event(TuiDataEvent::AdaptMaterializeResult(Err(anyhow::anyhow!(
                "materialize failed"
            ))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert_eq!(screen.step, AdaptStep::Failed);
            assert_eq!(
                screen.error.as_ref().unwrap().phase,
                AdaptStep::Materializing
            );
        }

        #[test]
        fn cancelled_screen_ignores_scan_result() {
            let mut app = app_with_adapt_screen();
            let screen = app.screen_state.adapt_screen.as_mut().unwrap();
            screen.cancelled = true;
            screen.results = crate::tui::screens::adapt::AdaptResults::default();

            app.handle_data_event(TuiDataEvent::AdaptScanResult(Ok(Box::new(make_profile()))));

            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            // Step stays at Scanning (not transitioned)
            assert_eq!(screen.step, AdaptStep::Scanning);
            assert!(screen.results.profile.is_none());
            assert!(app.pending_commands.is_empty());
        }

        #[test]
        fn full_pipeline_happy_path() {
            let mut app = app_with_adapt_screen();

            // Phase 1: Scan
            app.handle_data_event(TuiDataEvent::AdaptScanResult(Ok(Box::new(make_profile()))));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Analyzing
            );

            // Phase 2: Analyze
            let cmd = app.pending_commands.pop().unwrap();
            assert!(matches!(cmd, TuiCommand::RunAdaptAnalyze(_, _)));
            app.handle_data_event(TuiDataEvent::AdaptAnalyzeResult(Ok(make_report())));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Consolidating
            );

            // Phase 2.5: Consolidate (PRD)
            let cmd = app.pending_commands.pop().unwrap();
            assert!(matches!(cmd, TuiCommand::RunAdaptConsolidate(_, _, _)));
            app.handle_data_event(TuiDataEvent::AdaptConsolidateResult(Ok(
                "# PRD: Test".to_string()
            )));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Planning
            );

            // Phase 3: Plan
            let cmd = app.pending_commands.pop().unwrap();
            assert!(matches!(cmd, TuiCommand::RunAdaptPlan(_, _, _, _)));
            app.handle_data_event(TuiDataEvent::AdaptPlanResult(Ok(make_plan())));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Review
            );
            assert!(
                app.pending_commands.is_empty(),
                "#1281: Review pauses the run"
            );

            // Phase 3.25: Review ⏎ ⏎ (dispatch then queues RunAdaptScaffold)
            let action = press_review_write(&mut app);
            assert!(matches!(
                action,
                crate::tui::screens::ScreenAction::StartAdaptPipeline(_)
            ));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Scaffolding
            );

            // Phase 3.5: Scaffold
            use crate::adapt::types::ScaffoldResult;
            app.handle_data_event(TuiDataEvent::AdaptScaffoldResult(Ok(ScaffoldResult {
                files: vec![],
                created_count: 0,
                skipped_count: 0,
            })));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Materializing
            );

            // Phase 4: Materialize
            let cmd = app.pending_commands.pop().unwrap();
            assert!(matches!(cmd, TuiCommand::RunAdaptMaterialize(_, _)));
            app.handle_data_event(TuiDataEvent::AdaptMaterializeResult(Ok(
                make_materialize_result(),
            )));
            assert_eq!(
                app.screen_state.adapt_screen.as_ref().unwrap().step,
                AdaptStep::Complete
            );

            // All results stored
            let screen = app.screen_state.adapt_screen.as_ref().unwrap();
            assert!(screen.results.profile.is_some());
            assert!(screen.results.report.is_some());
            assert!(screen.results.plan.is_some());
            assert!(screen.results.materialize.is_some());
        }

        #[test]
        fn home_screen_a_key_navigates_to_adapt_wizard() {
            use crate::tui::screens::home::{HomeScreen, ProjectInfo};
            use crate::tui::screens::test_helpers::key_event;
            use crate::tui::screens::{Screen, ScreenAction};
            use crossterm::event::KeyCode;

            let mut screen = HomeScreen::new(
                ProjectInfo {
                    repo: "owner/repo".to_string(),
                    branch: "main".to_string(),
                    username: None,
                },
                vec![],
                vec![],
            );

            let action = screen.handle_input(
                &key_event(KeyCode::Char('a')),
                crate::tui::navigation::InputMode::Normal,
            );
            assert_eq!(action, ScreenAction::Push(TuiMode::AdaptWizard));
        }
    }
}
