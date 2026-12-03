use super::app;
use super::screens::{self, Screen, ScreenAction};
use crate::provider::types::Issue;
use crate::session::transition::TransitionReason;
use crate::util::sanitize::sanitize_log;
use crossterm::event::Event;
use std::collections::BTreeSet;

/// Fire wizard step-entry hooks so internal transitions (Enter advances
/// inside the wizard) trigger the same fetch/launch side effects as a
/// fresh Push. Idempotent — guarded by the wizard's own `entered_*` checks.
pub(super) fn tick_wizard_step_hooks(app: &mut app::App) {
    // Before the issue-wizard early return, which used to make the
    // milestone block unreachable (#1284).
    tick_milestone_wizard_hooks(app);
    if app.tui_mode != app::TuiMode::IssueWizard {
        return;
    }
    let (start_dep_fetch, start_review, start_improve) =
        match app.screen_state.issue_wizard_screen.as_ref() {
            Some(s) => (
                s.entered_dependencies_step(),
                s.ai_review_requested(),
                s.improve_requested(),
            ),
            None => (false, false, false),
        };
    if start_dep_fetch {
        if let Some(ref mut s) = app.screen_state.issue_wizard_screen {
            s.begin_dependency_fetch();
        }
        app.pending_commands
            .push(app::TuiCommand::FetchWizardDependencies);
    }
    if start_review {
        let payload = app
            .screen_state
            .issue_wizard_screen
            .as_ref()
            .map(|s| s.payload().clone());
        if let Some(payload) = payload {
            if let Some(ref mut s) = app.screen_state.issue_wizard_screen {
                s.begin_ai_review();
            }
            app.pending_commands
                .push(app::TuiCommand::LaunchAiReview(payload));
        }
    }
    if start_improve {
        let pair = app.screen_state.issue_wizard_screen.as_ref().map(|s| {
            (
                s.payload().clone(),
                s.review_text().unwrap_or("").to_string(),
            )
        });
        if let Some((payload, critique)) = pair {
            if let Some(ref mut s) = app.screen_state.issue_wizard_screen {
                s.mark_improve_enqueued();
            }
            app.pending_commands
                .push(app::TuiCommand::LaunchAiImprove(payload, critique));
        }
    }

    let needs_create = app
        .screen_state
        .issue_wizard_screen
        .as_ref()
        .map(|s| {
            matches!(
                s.step(),
                crate::tui::screens::issue_wizard::IssueWizardStep::Creating
            ) && s.create_in_flight()
                && !s.create_enqueued()
        })
        .unwrap_or(false);
    if needs_create {
        let payload = app
            .screen_state
            .issue_wizard_screen
            .as_ref()
            .map(|s| s.payload().clone());
        if let Some(payload) = payload {
            if let Some(ref mut s) = app.screen_state.issue_wizard_screen {
                s.mark_create_enqueued();
            }
            app.pending_commands
                .push(app::TuiCommand::CreateIssue(payload));
        }
    }
}

/// Milestone wizard: AiStructuring planning launch + Materializing creation.
fn tick_milestone_wizard_hooks(app: &mut app::App) {
    // Milestone wizard: AiStructuring auto-launch + Materializing creation.
    if app.tui_mode == app::TuiMode::MilestoneWizard {
        let (start_planning, start_creating) =
            match app.screen_state.milestone_wizard_screen.as_ref() {
                Some(s) => (
                    s.entered_ai_structuring_step(),
                    matches!(
                        s.step(),
                        crate::tui::screens::milestone_wizard::MilestoneWizardStep::Materializing
                    ) && s.materialize_progress().is_some()
                        && !s.materialize_enqueued(),
                ),
                None => (false, false),
            };
        if start_planning {
            let payload = app
                .screen_state
                .milestone_wizard_screen
                .as_ref()
                .map(|s| s.payload().clone());
            if let Some(payload) = payload {
                if let Some(ref mut s) = app.screen_state.milestone_wizard_screen {
                    s.start_planning();
                }
                app.pending_commands
                    .push(app::TuiCommand::LaunchAiPlanning(payload));
            }
        }
        if start_creating {
            let plan = app
                .screen_state
                .milestone_wizard_screen
                .as_ref()
                .and_then(|s| s.generated_plan().cloned());
            if let Some(plan) = plan {
                if let Some(ref mut s) = app.screen_state.milestone_wizard_screen {
                    s.mark_materialize_enqueued();
                }
                app.pending_commands
                    .push(app::TuiCommand::CreateMilestoneWithIssues(plan));
            }
        }
    }
}

pub(super) fn dispatch_to_active_screen_then_hook(
    app: &mut app::App,
    event: &Event,
) -> Option<ScreenAction> {
    let action = dispatch_to_active_screen(app, event);
    tick_wizard_step_hooks(app);
    if matches!(app.tui_mode, app::TuiMode::Settings) {
        app.process_pending_caveman_toggle();
        app.process_pending_settings_bypass();
    }
    action
}

pub(super) fn dispatch_to_active_screen(app: &mut app::App, event: &Event) -> Option<ScreenAction> {
    use crate::tui::navigation::InputMode;

    // Special-case the screens that don't fit the Screen trait shape (they
    // need access to App-owned data alongside their own state).
    if matches!(app.tui_mode, app::TuiMode::Prd) {
        return Some(crate::tui::screens::prd_dispatch::dispatch_input(
            app, event,
        ));
    }
    if matches!(app.tui_mode, app::TuiMode::BypassWarning) {
        return Some(crate::tui::screens::bypass_dispatch::dispatch_input(
            app, event,
        ));
    }
    if matches!(app.tui_mode, app::TuiMode::Roadmap) {
        return Some(crate::tui::screens::roadmap_dispatch::dispatch_input(
            app, event,
        ));
    }
    // #1264: Home is Mission Control; it reads the queue and the pool.
    if matches!(app.tui_mode, app::TuiMode::Landing) {
        return Some(crate::tui::screens::home::mission::dispatch::dispatch_input(app, event));
    }

    // #1280: the cockpit keys first; the launcher letters get the rest.
    if matches!(app.tui_mode, app::TuiMode::Dashboard)
        && let Some(action) = crate::tui::screens::dashboard::dispatch::dispatch_input(app, event)
    {
        return Some(action);
    }

    let screen: &mut dyn Screen = match app.tui_mode {
        app::TuiMode::Dashboard => app.screen_state.home_screen.as_mut()?,
        app::TuiMode::Landing => app.screen_state.landing_screen.as_mut()?,
        app::TuiMode::IssueWizard => app.screen_state.issue_wizard_screen.as_mut()?,
        app::TuiMode::ProjectStats => app.screen_state.project_stats_screen.as_mut()?,
        app::TuiMode::MilestoneWizard => app.screen_state.milestone_wizard_screen.as_mut()?,
        app::TuiMode::IssueBrowser => app.screen_state.issue_browser_screen.as_mut()?,
        app::TuiMode::MilestoneView => app.screen_state.milestone_screen.as_mut()?,
        app::TuiMode::PromptInput => app.screen_state.prompt_input_screen.as_mut()?,
        app::TuiMode::Interaction => app.screen_state.interaction_screen.as_mut()?,
        app::TuiMode::QueueConfirmation => app.screen_state.queue_confirmation_screen.as_mut()?,
        app::TuiMode::HollowRetry => app.screen_state.hollow_retry_screen.as_mut()?,
        app::TuiMode::AdaptFollowUp => app.screen_state.adapt_follow_up_screen.as_mut()?,
        app::TuiMode::Sanitize => app.screen_state.sanitize_screen.as_mut()?,
        app::TuiMode::Settings => app.screen_state.settings_screen.as_mut()?,
        app::TuiMode::AdaptWizard => app.screen_state.adapt_screen.as_mut()?,
        app::TuiMode::PrReview => app.screen_state.pr_review_screen.as_mut()?,
        app::TuiMode::ReleaseNotes => app.screen_state.release_notes_screen.as_mut()?,
        app::TuiMode::Network => app.screen_state.network_screen.as_mut()?,
        app::TuiMode::MilestoneHealth => app.screen_state.milestone_health_screen.as_mut()?,
        app::TuiMode::CiErrorReview => app.screen_state.ci_error_review_screen.as_mut()?,
        app::TuiMode::TeamWizard => app.screen_state.team_wizard_screen.as_mut()?,
        app::TuiMode::AdoptPicker => app.screen_state.adopt_picker_screen.as_mut()?,
        app::TuiMode::FleetBoard => app.screen_state.fleet_board_screen.as_mut()?,
        _ => return None,
    };
    let mode = screen.desired_input_mode().unwrap_or(InputMode::Normal);
    let action = screen.handle_input(event, mode);
    // Drain any pending TuiCommand the milestone-health reducer enqueued.
    if matches!(app.tui_mode, app::TuiMode::MilestoneHealth)
        && let Some(s) = app.screen_state.milestone_health_screen.as_mut()
        && let Some(cmd) = s.take_pending_command()
    {
        app.pending_commands.push(cmd);
    }
    // #1265: Milestones `r` asked for a reload.
    if matches!(app.tui_mode, app::TuiMode::MilestoneView)
        && let Some(s) = app.screen_state.milestone_screen.as_mut()
        && s.take_reload()
    {
        app.pending_commands.push(app::TuiCommand::FetchMilestones);
    }
    Some(action)
}

/// Dispatch a bracketed-paste payload to the currently focused screen.
///
/// Synthesises `Event::Paste(text.to_string())` and routes it through the
/// same `Screen::handle_input` path as keys. Screens without a text field
/// fall through to `ScreenAction::None`.
pub(super) fn dispatch_paste_to_active_screen(app: &mut app::App, text: &str) {
    let event = Event::Paste(text.to_string());
    if let Some(action) = dispatch_to_active_screen(app, &event) {
        handle_screen_action(app, action);
    }
}

/// Returns milestone issues only when navigating from `MilestoneView`.
fn milestone_issues_if_applicable(app: &app::App) -> Option<Vec<Issue>> {
    if app.tui_mode != app::TuiMode::MilestoneView {
        return None;
    }
    app.screen_state.milestone_screen.as_ref().and_then(|ms| {
        ms.selected_milestone().and_then(|entry| {
            let open_issues: Vec<Issue> = entry
                .issues
                .iter()
                .filter(|i| i.state == "open")
                .cloned()
                .collect();
            if open_issues.is_empty() {
                None
            } else {
                Some(open_issues)
            }
        })
    })
}

/// Re-run project-stack detection from disk, merge into the existing
/// `maestro.toml`, reload the config, and re-seed the Settings screen.
fn handle_reset_settings_from_detection(app: &mut app::App) {
    use crate::init::{FsProjectDetector, RenderOutcome, render_or_merge, walk};
    use crate::tui::activity_log::LogLevel;

    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let target = match app.config_path.clone() {
        Some(p) => p,
        None => walk::find_project_root(&cwd).join("maestro.toml"),
    };

    if !target.exists() {
        app.activity_log.push_simple(
            "Settings".into(),
            format!(
                "Reset failed: no maestro.toml at {} — run `maestro init` first.",
                target.display()
            ),
            LogLevel::Warn,
        );
        return;
    }

    let project_root = target.parent().unwrap_or(&cwd).to_path_buf();
    let existing = match std::fs::read_to_string(&target) {
        Ok(s) => s,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!("Reset failed reading {}: {}", target.display(), e),
                LogLevel::Error,
            );
            return;
        }
    };

    let detector = FsProjectDetector::new();
    let outcome = match render_or_merge(&detector, &project_root, Some(&existing)) {
        Ok(o) => o,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!("Reset failed: {e}"),
                LogLevel::Error,
            );
            return;
        }
    };

    let RenderOutcome::Merged { stacks, report } = outcome else {
        tracing::warn!("render_or_merge returned Fresh on reset path");
        return;
    };

    if let Err(e) = std::fs::write(&target, &report.merged_toml) {
        app.activity_log.push_simple(
            "Settings".into(),
            format!("Reset failed writing {}: {}", target.display(), e),
            LogLevel::Error,
        );
        return;
    }

    let cfg = match crate::config::Config::load(&target) {
        Ok(c) => c,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!("Reset wrote file but reload failed: {e}"),
                LogLevel::Error,
            );
            return;
        }
    };

    let stack_names = if stacks.is_empty() {
        "no stacks".to_string()
    } else {
        stacks.iter().map(|s| s.id()).collect::<Vec<_>>().join(", ")
    };
    let added = report.keys_added.len();
    let preserved = report.keys_preserved.len();

    if let Some(s) = app.screen_state.settings_screen.as_mut() {
        *s = crate::tui::screens::SettingsScreen::new(cfg.clone(), app.flags.clone())
            .with_config_path(target.clone());
        s.show_caveman_status(format!(
            "Detected {stack_names}; +{added} key(s), preserved {preserved} customized."
        ));
    }
    app.config = Some(cfg);
    app.activity_log.push_simple(
        "Settings".into(),
        format!(
            "Reset complete at {}: detected {stack_names}, +{added} key(s), preserved {preserved} customized.",
            target.display()
        ),
        LogLevel::Info,
    );
}

/// Normalize the `[agents]` section in `maestro.toml` with the same
/// insertion plan surfaced by `maestro doctor`.
fn handle_normalize_agent_config(app: &mut app::App) {
    use crate::init::walk;
    use crate::tui::activity_log::LogLevel;

    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let target = match app.config_path.clone() {
        Some(p) => p,
        None => walk::find_project_root(&cwd).join("maestro.toml"),
    };

    if !target.exists() {
        app.activity_log.push_simple(
            "Settings".into(),
            format!(
                "Agent config normalization failed: no maestro.toml at {}.",
                target.display()
            ),
            LogLevel::Warn,
        );
        return;
    }

    let existing = match std::fs::read_to_string(&target) {
        Ok(s) => s,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!(
                    "Agent config normalization failed reading {}: {}",
                    target.display(),
                    e
                ),
                LogLevel::Error,
            );
            return;
        }
    };

    let plan = match crate::config::plan_agent_config_upgrade(&existing) {
        Ok(plan) => plan,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!("Agent config normalization failed: {e}"),
                LogLevel::Error,
            );
            return;
        }
    };

    if !plan.needs_update {
        if let Some(s) = app.screen_state.settings_screen.as_mut() {
            s.show_caveman_status(format!(
                "Agent config already normalized ({})",
                plan.version.label()
            ));
        }
        app.activity_log.push_simple(
            "Settings".into(),
            format!("Agent config already normalized ({})", plan.version.label()),
            LogLevel::Info,
        );
        return;
    }

    if let Err(e) = std::fs::write(&target, &plan.normalized_toml) {
        app.activity_log.push_simple(
            "Settings".into(),
            format!(
                "Agent config normalization failed writing {}: {}",
                target.display(),
                e
            ),
            LogLevel::Error,
        );
        return;
    }

    let cfg = match crate::config::Config::load(&target) {
        Ok(c) => c,
        Err(e) => {
            app.activity_log.push_simple(
                "Settings".into(),
                format!("Agent config normalization wrote file but reload failed: {e}"),
                LogLevel::Error,
            );
            return;
        }
    };

    if let Some(s) = app.screen_state.settings_screen.as_mut() {
        *s = crate::tui::screens::SettingsScreen::new(cfg.clone(), app.flags.clone())
            .with_config_path(target.clone());
        s.show_caveman_status(format!(
            "Normalized agent config from {}; +{} key(s).",
            plan.version.label(),
            plan.keys_added.len()
        ));
    }
    app.config = Some(cfg);
    app.activity_log.push_simple(
        "Settings".into(),
        format!(
            "Agent config normalized at {} from {}; +{} key(s). This uses the v0.25 [agents] schema consumed by v0.27 teams.",
            target.display(),
            plan.version.label(),
            plan.keys_added.len()
        ),
        LogLevel::Info,
    );
}

/// Open (or re-open) the Interaction screen for an issue. Re-entry reuses an
/// active session and skips creation + the launch dialog; otherwise a fresh
/// session (with worktree) is created. Logs a `resumed`/`started` line and
/// navigates to the screen (#738).
pub(crate) fn open_interaction_session(
    app: &mut app::App,
    issue_number: u64,
    produce_pr: bool,
    seed_prompt: Option<String>,
) {
    let resumed = app.pool.interactive_managed(issue_number).is_some();
    if !resumed {
        // Unified launch (#948): one real Interactive-mode Session.
        // Model/mode start from the configured defaults and are
        // re-resolved at first-turn dispatch once the issue cache is warm.
        app.pool.create_interaction_session(
            issue_number,
            produce_pr,
            app.session_config.default_model.clone(),
            app.session_config.default_mode.clone(),
            Some(app.selected_agent_id()),
        );
    }
    // Read the resolved agent id off the live session so the header reflects
    // who the turns actually run against (#929), not a hardcoded "claude".
    let (mut screen, agent_label, agent_id) = {
        let managed = app
            .pool
            .interactive_managed(issue_number)
            .expect("interactive session exists or was just created");
        let agent_label = crate::tui::agent_badge::agent_label(managed.session.agent_id.as_deref());
        let agent_id = managed.session.agent_id.clone();
        (
            screens::InteractionScreen::for_managed(managed),
            agent_label,
            agent_id,
        )
    };
    // Resolve the model the SAME way the first turn will (#929): from the
    // selected agent's config, not the launch-time default. The session
    // still carries the default model until the first turn re-resolves it,
    // so reading `session.model` here would show Claude's `opus` for a
    // non-Claude agent. Keep header + turn in lockstep.
    let labels = app
        .lookup_issue(issue_number)
        .map(|i| i.labels.clone())
        .unwrap_or_default();
    let model = app.resolve_model_and_mode(&labels, agent_id.as_deref()).0;
    // Surface the resolved provider + model so the user knows who they are
    // talking to (#738 QA, #929 multi-provider).
    screen.set_provider_context(agent_label, model);
    // Name the work in the header, like the sessions view: look the title up
    // from the issue cache, falling back to the browser's loaded list (#738 QA).
    let title = app
        .lookup_issue(issue_number)
        .map(|i| i.title.clone())
        .unwrap_or_default();
    screen.set_issue_title(title);

    // A NEW session's first turn IS the issue work: build the real issue
    // prompt + system-prompt appendix, identical to a one-shot (#946). The
    // dialog text rides along as a custom instruction. Re-entry injects
    // nothing — we don't seed an ongoing chat.
    let first_turn = if resumed {
        None
    } else {
        app.build_interaction_launch_prompt(issue_number, &seed_prompt)
    };
    // A non-resumed launch with no built prompt means the issue is not yet in
    // the cache/browser. Instead of seeding bare dialog text (pre-#953), defer
    // the first turn and fetch the issue so the agent always gets the real
    // issue context. The fetch result lands on `InteractionIssueFetched`.
    let needs_fetch = !resumed && first_turn.is_none();

    if let Some(prompt) = first_turn.clone() {
        screen.seed_turn(prompt);
    }

    app.screen_state.interaction_screen = Some(screen);
    {
        // Lifecycle span + pinned activity line (#742).
        let span = tracing::info_span!("interaction.launch", issue = issue_number, resumed);
        let _guard = span.enter();
        let activity = if resumed {
            crate::work::activity::InteractionActivity::Resumed {
                issue: issue_number,
            }
        } else {
            crate::work::activity::InteractionActivity::Launched {
                issue: issue_number,
                produce_pr,
                transport: app.interaction_transport_label(),
            }
        };
        app.activity_log.emit_interaction(&activity);
    }

    if let Some(prompt) = first_turn {
        app.pending_commands
            .push(app::TuiCommand::SendInteractionTurn {
                issue_number,
                prompt,
                model: app.session_config.default_model.clone(),
            });
    } else if needs_fetch {
        app.activity_log.push_simple(
            "INTERACTION".into(),
            format!("fetching #{issue_number} to build the first turn…"),
            crate::tui::activity_log::LogLevel::Info,
        );
        app.pending_commands
            .push(app::TuiCommand::FetchInteractionIssue {
                issue_number,
                seed_prompt,
            });
    }

    app.navigate_to(app::TuiMode::Interaction);
}

/// Surface an adoption refusal on the screen that asked for it (the picker
/// or the Fleet board), and in the activity log. That screen stays open so
/// another row can be picked.
fn refuse_adoption(app: &mut app::App, reason: String) {
    // The reason can embed the transcript cwd, which is untrusted.
    let message = sanitize_log(&format!("adoption refused: {reason}"));
    app.activity_log.push_simple(
        "ADOPT".into(),
        message.clone(),
        crate::tui::activity_log::LogLevel::Warn,
    );
    if app.tui_mode == app::TuiMode::FleetBoard {
        if let Some(board) = app.screen_state.fleet_board_screen.as_mut() {
            board.set_status(message);
        }
    } else if let Some(picker) = app.screen_state.adopt_picker_screen.as_mut() {
        picker.set_status(message);
    }
}

/// Adopt the external conversation picked on the AdoptPicker (#1054):
/// create the adopted session in the pool bound to the external id, open
/// the Interaction screen on it, and navigate. The model is the app's
/// configured default (`[sessions] default_model`) — adoption is
/// Claude-Code-only per the #1051 council scope, so no per-agent model
/// resolution. On a refused id the picker stays open with a warning line
/// instead of navigating.
fn adopt_external_session(
    app: &mut app::App,
    agent_session_id: String,
    cwd: std::path::PathBuf,
    title: Option<String>,
) {
    let model = app.session_config.default_model.clone();
    let outcome =
        match app
            .pool
            .create_adopted_session(&agent_session_id, cwd.clone(), title.clone(), model)
        {
            Ok(outcome) => outcome,
            Err(e) => {
                refuse_adoption(app, e.to_string());
                return;
            }
        };

    // Name the work in the header from the transcript title, falling back
    // to the repo the conversation ran in (#738 QA convention).
    let header_title = title.unwrap_or_else(|| {
        cwd.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "external conversation".to_string())
    });

    if !show_interaction_screen(app, outcome.session_id, Some(header_title)) {
        refuse_adoption(app, "session vanished before it could open".to_string());
        return;
    }
    app.activity_log.push_simple(
        "ADOPT".into(),
        format!(
            "Adopted external session {agent_session_id} in {}",
            sanitize_log(&cwd.display().to_string())
        ),
        crate::tui::activity_log::LogLevel::Info,
    );
    if outcome.live_warning {
        // The #1053 warning surfaced as UI: the badge on the picker row and
        // this line — advisory, adoption proceeds (council verdict).
        app.activity_log.push_simple(
            "ADOPT".into(),
            "Transcript modified recently — the source session may still be live.".into(),
            crate::tui::activity_log::LogLevel::Warn,
        );
    }
}

/// Open the Interaction screen on an active pool session and navigate to
/// it. `false` when the session is not active (finished or queued), with
/// nothing changed.
fn show_interaction_screen(
    app: &mut app::App,
    session_id: uuid::Uuid,
    header_title: Option<String>,
) -> bool {
    let model = app.session_config.default_model.clone();
    let Some(managed) = app.pool.get_active_mut(session_id) else {
        return false;
    };
    let agent_label = crate::tui::agent_badge::agent_label(managed.session.agent_id.as_deref());
    let mut screen = screens::InteractionScreen::for_managed(managed);
    screen.set_provider_context(agent_label, model);
    if let Some(title) = header_title {
        screen.set_issue_title(title);
    }
    app.screen_state.interaction_screen = Some(screen);
    app.navigate_to(app::TuiMode::Interaction);
    true
}

/// Enter on a pool row of the Fleet board (#1067). Only an active
/// interactive session has a detail screen (Interaction). Any other row
/// stays on the board, which says why on its status line: the Dashboard has
/// no status surface to show the reason on. Nothing navigates silently.
fn open_fleet_row(app: &mut app::App, session_id: uuid::Uuid) {
    let Some(session) = app.pool.get_session(session_id) else {
        fleet_notice(
            app,
            "That session is no longer in the pool.".to_string(),
            crate::tui::activity_log::LogLevel::Warn,
        );
        return;
    };
    let interactive = session.session_mode == crate::session::types::SessionMode::Interactive;
    let title = session.issue_title.clone();
    if !(interactive && show_interaction_screen(app, session_id, title)) {
        fleet_notice(
            app,
            "No detail view for this session. It is finished, queued or not interactive."
                .to_string(),
            crate::tui::activity_log::LogLevel::Info,
        );
    }
}

/// `⏎` on an issue held by a one-shot session (#1268): open the Fleet board
/// on that session's row and say on its status line what holds the issue.
/// A one-shot session has no chat to reopen, so the board is the one screen
/// that shows it.
fn open_held_session(app: &mut app::App, issue_number: u64, session_id: uuid::Uuid, queued: bool) {
    handle_screen_action(app, ScreenAction::Push(app::TuiMode::FleetBoard));
    let short: String = session_id.to_string().chars().take(8).collect();
    let message = if queued {
        format!("#{issue_number} is queued in session {short}. It starts when a slot opens.")
    } else {
        format!("#{issue_number} is running in one-shot session {short}. Its row is selected here.")
    };
    if let Some(board) = app.screen_state.fleet_board_screen.as_mut() {
        board.select_pool_session(session_id);
    }
    fleet_notice(app, message, crate::tui::activity_log::LogLevel::Info);
}

/// A Fleet board notice, shown on the board's status line and in the log.
fn fleet_notice(app: &mut app::App, message: String, level: crate::tui::activity_log::LogLevel) {
    app.activity_log
        .push_simple("FLEET".into(), sanitize_log(&message), level);
    if let Some(board) = app.screen_state.fleet_board_screen.as_mut() {
        board.set_status(message);
    }
}

/// Push Settings and land on its Budget tab: the one fix for a budget
/// block, shared by the pre-spawn gate's `b` and the launch dialog's `b`.
pub(crate) fn open_budget_settings(app: &mut app::App) {
    handle_screen_action(app, ScreenAction::Push(app::TuiMode::Settings));
    if let Some(screen) = app.screen_state.settings_screen.as_mut() {
        screen.jump_to_tab(screens::settings::SettingsTab::Budget);
    }
}

/// Process a ScreenAction returned by a screen's input handler.
pub(crate) fn handle_screen_action(app: &mut app::App, action: ScreenAction) {
    match action {
        ScreenAction::None => {}
        ScreenAction::LogActivity {
            tag,
            message,
            level,
        } => {
            app.activity_log.push_simple(tag, message, level);
        }
        ScreenAction::Push(mode) => {
            match mode {
                app::TuiMode::Landing => {
                    app.screen_state
                        .landing_screen
                        .get_or_insert_with(screens::LandingScreen::new);
                }
                app::TuiMode::IssueWizard => {
                    app.screen_state
                        .issue_wizard_screen
                        .get_or_insert_with(screens::IssueWizardScreen::new);
                }
                app::TuiMode::ProjectStats => {
                    let plan = app
                        .screen_state
                        .project_stats_screen
                        .get_or_insert_with(screens::ProjectStatsScreen::new)
                        .start_refresh();
                    app.pending_commands
                        .push(app::TuiCommand::FetchProjectStats(plan));
                }
                app::TuiMode::MilestoneWizard => {
                    let provider_kind = app
                        .config
                        .as_ref()
                        .map(|c| c.provider.kind)
                        .unwrap_or_default();
                    app.screen_state
                        .milestone_wizard_screen
                        .get_or_insert_with(|| {
                            screens::MilestoneWizardScreen::with_provider_kind(provider_kind)
                        });
                }
                app::TuiMode::IssueBrowser => {
                    let layout = app
                        .config
                        .as_ref()
                        .map(|c| c.tui.layout.clone())
                        .unwrap_or_default();
                    let launch_defaults = app
                        .config
                        .as_ref()
                        .map(|c| c.launch_defaults())
                        .unwrap_or((true, false));
                    if let Some(issues) = milestone_issues_if_applicable(app) {
                        app.screen_state.issue_browser_screen = Some(
                            screens::IssueBrowserScreen::new(issues)
                                .with_layout(layout)
                                .with_launch_defaults(launch_defaults),
                        );
                    } else {
                        // Fresh screen for "All Issues" — never reuse a
                        // milestone-scoped screen (fixes #117).
                        let mut screen = screens::IssueBrowserScreen::new(vec![])
                            .with_layout(layout)
                            .with_launch_defaults(launch_defaults);
                        screen.loading = true;
                        app.screen_state.issue_browser_screen = Some(screen);
                        app.pending_commands.push(app::TuiCommand::FetchIssues);
                    }
                }
                app::TuiMode::MilestoneView if app.screen_state.milestone_screen.is_none() => {
                    let mut screen = screens::MilestoneScreen::new(vec![]);
                    screen.loading = true;
                    app.screen_state.milestone_screen = Some(screen);
                    app.pending_commands.push(app::TuiCommand::FetchMilestones);
                }
                app::TuiMode::Settings => {
                    // Re-read settings.json on entry so external edits are reflected.
                    let caveman = app.caveman_mode();
                    let config_clone = app.config.clone();
                    if let Some(config) = config_clone {
                        let mut screen = screens::SettingsScreen::new(config, app.flags.clone())
                            .with_caveman_mode(caveman);
                        if let Some(ref path) = app.config_path {
                            screen = screen.with_config_path(path.clone());
                        } else {
                            tracing::warn!(
                                "No config path resolved at boot — Settings save will surface an error"
                            );
                        }
                        app.screen_state.settings_screen = Some(screen);
                    }
                }
                app::TuiMode::AdaptWizard => {
                    let provider_kind = app
                        .config
                        .as_ref()
                        .map(|c| c.provider.kind)
                        .unwrap_or_default();
                    app.screen_state.adapt_screen = Some(
                        crate::tui::screens::adapt::AdaptScreen::with_provider_kind(provider_kind),
                    );
                }
                app::TuiMode::PrReview => {
                    app.screen_state.pr_review_screen =
                        Some(crate::tui::screens::pr_review::PrReviewScreen::new());
                    app.pending_commands.push(app::TuiCommand::FetchOpenPrs);
                }
                app::TuiMode::ReleaseNotes => {
                    app.screen_state.release_notes_screen =
                        Some(crate::tui::screens::ReleaseNotesScreen::new());
                }
                app::TuiMode::Network => {
                    app.network_probe_seq += 1;
                    let probe_id = app.network_probe_seq;
                    app.screen_state.network_screen =
                        Some(crate::tui::screens::NetworkScreen::with_probe_id(probe_id));
                    app.pending_commands
                        .push(app::TuiCommand::RunNetworkProbe(probe_id));
                }
                app::TuiMode::PromptInput => {
                    app.screen_state.prompt_input_screen =
                        Some(app::helpers::create_prompt_input_screen(
                            &app.prompt_history,
                            app.config
                                .as_ref()
                                .map(|c| c.launch_defaults())
                                .unwrap_or((true, false)),
                        ));
                }
                app::TuiMode::Interaction => {
                    app.screen_state
                        .interaction_screen
                        .get_or_insert_with(screens::InteractionScreen::new);
                }
                app::TuiMode::AdoptPicker => {
                    // Sync scan (the #1052 library call): a local-disk walk,
                    // ~1s per 120 transcripts. Ceiling: a machine with
                    // thousands of transcripts stalls this frame — move the
                    // scan behind a TuiCommand if that ever bites.
                    app.screen_state.adopt_picker_screen = Some(screens::AdoptPickerScreen::scan(
                        std::time::SystemTime::now(),
                    ));
                }
                app::TuiMode::FleetBoard => {
                    // Scan on open (#1067), off the UI thread (#1275). No timer.
                    use screens::fleet_board::{FleetBoardScreen, scan::next_scan_id};
                    let scan_id = next_scan_id();
                    let repo = FleetBoardScreen::current_repo();
                    let pool: Vec<crate::session::types::Session> =
                        app.pool.all_sessions().into_iter().cloned().collect();
                    // Pool rows are in memory: list them now, so a row can be selected
                    // on open (#1598). Transcript rows stream in after.
                    let board = {
                        let pool_refs: Vec<&crate::session::types::Session> = pool.iter().collect();
                        let mut board = FleetBoardScreen::scanning(
                            std::time::SystemTime::now(),
                            &repo,
                            scan_id,
                        );
                        board.apply_scan_rows(
                            scan_id,
                            screens::fleet_board::rows::build_rows(&pool_refs, &repo, &[]),
                        );
                        board
                    };
                    app.screen_state.fleet_board_screen = Some(board);
                    app.pending_commands.push(app::TuiCommand::ScanFleet {
                        scan_id,
                        pool,
                        repo,
                    });
                }
                app::TuiMode::MilestoneHealth => {
                    app.screen_state.milestone_health_screen =
                        Some(crate::tui::screens::milestone_health::MilestoneHealthScreen::new());
                    app.pending_commands.push(app::TuiCommand::FetchMilestones);
                }
                app::TuiMode::TeamWizard => {
                    let provider_kind = app
                        .config
                        .as_ref()
                        .map(|c| c.provider.kind)
                        .unwrap_or_default();
                    let screen = app
                        .screen_state
                        .team_wizard_screen
                        .get_or_insert_with(|| screens::TeamWizardScreen::new(provider_kind));
                    populate_team_wizard_data(screen, app.config.as_ref());
                    // Warm the issue_metas cache so the IssuePicker
                    // autocomplete (#876) renders suggestions on first
                    // entry. Previously the cache was only populated
                    // when the user visited the Issue Browser first, an
                    // undocumented prereq — surfaced during #880 manual QA.
                    if screen.issue_metas().is_empty() {
                        app.pending_commands.push(app::TuiCommand::FetchIssues);
                    }
                }
                _ => {}
            }
            app.navigate_to(mode);
            tick_wizard_step_hooks(app);
        }
        ScreenAction::Pop => {
            match app.tui_mode {
                app::TuiMode::IssueBrowser => {
                    app.screen_state.issue_browser_screen = None;
                }
                app::TuiMode::IssueWizard => {
                    app.screen_state.issue_wizard_screen = None;
                }
                app::TuiMode::MilestoneWizard => {
                    app.screen_state.milestone_wizard_screen = None;
                }
                app::TuiMode::TeamWizard => {
                    app.screen_state.team_wizard_screen = None;
                }
                app::TuiMode::MilestoneView => {
                    app.screen_state.milestone_screen = None;
                }
                app::TuiMode::PromptInput => {
                    app.screen_state.prompt_input_screen = None;
                }
                app::TuiMode::Interaction => {
                    app.screen_state.interaction_screen = None;
                }
                app::TuiMode::QueueConfirmation => {
                    app.screen_state.queue_confirmation_screen = None;
                }
                app::TuiMode::HollowRetry => {
                    // #1287: Esc decides later. The dialog does not reopen
                    // on its own this run (#890), but the session is not
                    // dismissed: only the Skip option does that.
                    if let Some(screen) = app.screen_state.hollow_retry_screen.take() {
                        app.screen_state.hollow_later.insert(screen.session_id);
                    }
                }
                app::TuiMode::AdaptFollowUp => {
                    app.screen_state.adapt_follow_up_screen = None;
                }
                app::TuiMode::CiErrorReview => {
                    app.screen_state.ci_error_review_screen = None;
                }
                app::TuiMode::Sanitize => {
                    app.screen_state.sanitize_screen = None;
                }
                app::TuiMode::Settings => {
                    app.preview_theme = None;
                    app.screen_state.settings_screen = None;
                }
                app::TuiMode::AdaptWizard => {
                    app.screen_state.adapt_screen = None;
                }
                app::TuiMode::PrReview => {
                    app.screen_state.pr_review_screen = None;
                }
                app::TuiMode::ReleaseNotes => {
                    app.screen_state.release_notes_screen = None;
                }
                app::TuiMode::Network => {
                    app.screen_state.network_screen = None;
                }
                app::TuiMode::MilestoneHealth => {
                    app.screen_state.milestone_health_screen = None;
                }
                app::TuiMode::FleetBoard => {
                    app.screen_state.fleet_board_screen = None;
                }
                app::TuiMode::AdoptPicker => {
                    app.screen_state.adopt_picker_screen = None;
                }
                _ => {}
            }
            app.navigate_back_or_dashboard();
        }
        ScreenAction::RefreshSuggestions => {
            let already_loading = app
                .screen_state
                .home_screen
                .as_ref()
                .is_some_and(|s| s.loading_suggestions);
            if !already_loading {
                if let Some(ref mut screen) = app.screen_state.home_screen {
                    screen.start_loading_suggestions();
                }
                app.pending_commands
                    .push(app::TuiCommand::FetchSuggestionData);
            }
        }
        ScreenAction::CheckForUpdate => {
            app.activity_log.push_simple(
                "UPDATE".into(),
                "Checking for updates...".into(),
                crate::tui::activity_log::LogLevel::Info,
            );
            crate::tui::background_tasks::spawn_version_check(app.data_tx.clone());
        }
        ScreenAction::UpdateConfig(config) => {
            // Detect the one field that genuinely cannot live-apply:
            // `max_concurrent` is the SessionPool's fixed capacity, set
            // at App::new time. Everything else is rebuildable.
            let max_concurrent_changed = app
                .config
                .as_ref()
                .map(|c| c.sessions.max_concurrent != config.sessions.max_concurrent)
                .unwrap_or(false);
            // Default-provider change is live for new sessions but old
            // sessions keep their spawn-time agent. Surface both facts
            // in the activity log so the user knows they don't need to
            // restart maestro.
            let default_provider_changed = app
                .config
                .as_ref()
                .map(|c| c.agents.default != config.agents.default)
                .unwrap_or(false);
            let new_default_provider = config.agents.default.clone();

            // 1. Visual + flags (cheap, always safe).
            crate::icon_mode::init_from_config(config.tui.ascii_icons);
            app.flags
                .set_enabled(crate::flags::Flag::TurboQuant, config.turboquant.enabled);
            app.theme = crate::tui::theme::Theme::detect(&config.tui.theme);
            app.preview_theme = None;
            app.show_mascot = config.tui.show_mascot;
            app.mascot_style = config.tui.mascot_style;

            // 2. Pool-level session config. Affects the next-launched
            // session; already-running sessions keep their spawn-time
            // values (Claude reads its flags once at process start).
            // The pool is in bypass only after a pool-level confirm
            // (⌃B, Settings CONFIRM) or a CLI/config start; a mode's
            // bypass lights the chip but never the pool (#1411).
            let pool_was_bypass = app.pool.permission_mode() == "bypassPermissions";
            let new_permission_mode = config.effective_default_permission_mode();
            app.pool.set_permission_mode(new_permission_mode.clone());
            app.pool
                .set_allowed_tools(config.sessions.allowed_tools.clone());
            app.session_config.apply_config(&config.sessions);
            let guardrail = crate::prompts::resolve_guardrail(
                config.sessions.guardrail_prompt.as_deref(),
                &config.gates.test_command,
                &std::path::PathBuf::from("."),
            );
            app.pool.set_guardrail_prompt(guardrail);
            app.pool
                .set_knowledge_appendix(crate::adapt::knowledge::load_appendix());

            // 3. TurboQuant adapter rebuild (fork policy + pool wiring).
            let tq_adapter = if config.turboquant.enabled {
                Some(std::sync::Arc::new(
                    crate::turboquant::adapter::TurboQuantAdapter::new(config.turboquant.bit_width),
                ))
            } else {
                None
            };
            let mut fp = crate::session::fork::ForkPolicy::new(
                config.sessions.context_overflow.max_fork_depth,
            );
            if let Some(ref adapter) = tq_adapter {
                fp = fp.with_turboquant(
                    std::sync::Arc::clone(adapter),
                    config.turboquant.fork_handoff_budget,
                );
                app.pool.set_turboquant_adapter(
                    std::sync::Arc::clone(adapter),
                    config.turboquant.system_prompt_budget,
                );
            }
            app.fork_policy = Some(fp);
            app.turboquant_adapter = tq_adapter;

            // 4. Long-lived collaborators rebuilt from the new config.
            app.install_budget(&config.budget);
            app.model_router = Some(crate::models::ModelRouter::new(
                config.models.routing.clone(),
                config.effective_default_model(),
            ));
            app.notifications = crate::notifications::dispatcher::build_notification_dispatcher(
                &config.notifications,
            );
            app.plugin_runner = if config.plugins.is_empty() {
                None
            } else {
                Some(crate::plugins::runner::PluginRunner::new(
                    config.plugins.clone(),
                    crate::setup::DEFAULT_PLUGIN_TIMEOUT_SECS,
                ))
            };
            app.prompt_history
                .set_max_entries(config.sessions.max_prompt_history);

            // 5. Bypass flag follows permission_mode, but a save never
            // turns pool bypass on (#1411): only a typed CONFIRM answered
            // in this Settings flow does, and that already put the pool in
            // bypass. It turns bypass off only when the save itself moved
            // the mode off bypass; a ⌃B or CLI bypass stays on, pool
            // included.
            let should_bypass = new_permission_mode == "bypassPermissions";
            let saved_off = (app.config.as_ref())
                .is_some_and(|c| c.effective_default_permission_mode() == "bypassPermissions");
            if should_bypass && !pool_was_bypass {
                app.refuse_unconfirmed_bypass();
            } else if !should_bypass && pool_was_bypass && saved_off {
                app.deactivate_bypass("settings");
            } else if pool_was_bypass {
                app.pool
                    .set_permission_mode("bypassPermissions".to_string());
            }

            // 6. Activity-log feedback. Tells the user what happened and
            // — critically — calls out the one field that needs restart.
            app.activity_log.push_simple(
                "SETTINGS".into(),
                "Settings saved and applied (theme, sessions, budget, notifications, plugins)."
                    .into(),
                crate::tui::activity_log::LogLevel::Info,
            );
            if max_concurrent_changed {
                app.activity_log.push_simple(
                    "SETTINGS".into(),
                    format!(
                        "max_concurrent changed to {} — RESTART required (pool capacity is fixed at startup).",
                        config.sessions.max_concurrent
                    ),
                    crate::tui::activity_log::LogLevel::Warn,
                );
            }
            if default_provider_changed {
                // Honor the "Live for new sessions" promise: refresh
                // `App.selected_agent_id` and the pool's per-agent
                // provider map so the very next spawn picks the new
                // default. Previously this only ran at startup via
                // `App::configure`, which forced a restart to take
                // effect.
                app.apply_agents_config(&config);
                app.activity_log.push_simple(
                    "SETTINGS".into(),
                    format!(
                        "Default provider → `{new_default_provider}`. Live for new sessions; running sessions keep their original provider until they finish."
                    ),
                    crate::tui::activity_log::LogLevel::Info,
                );
            }

            app.config = Some(*config);
        }
        ScreenAction::ResetSettingsFromDetection => {
            handle_reset_settings_from_detection(app);
        }
        ScreenAction::NormalizeAgentConfig => {
            handle_normalize_agent_config(app);
        }
        ScreenAction::PreviewTheme(theme_config) => {
            if let Some(tc) = theme_config {
                app.preview_theme = Some(crate::tui::theme::Theme::detect(&tc));
            } else {
                app.preview_theme = None;
            }
        }
        ScreenAction::OpenInteractionDiff { worktree_path } => {
            // Diff base = merge-base(project base branch, HEAD) — the
            // PR-equivalent view (#918). Computed through the GitOps seam so
            // tests inject MockGitOps.
            let base = app
                .config
                .as_ref()
                .map(|c| c.project.base_branch.clone())
                .unwrap_or_else(|| "main".to_string());
            match app.git_ops.diff_against_merge_base(&worktree_path, &base) {
                Ok(diff) => {
                    if let Some(screen) = app.screen_state.interaction_screen.as_mut() {
                        screen.open_diff_review(&diff);
                    }
                }
                Err(err) => {
                    app.activity_log.push_simple(
                        "INTERACTION".into(),
                        format!("diff review unavailable: {err}"),
                        crate::tui::activity_log::LogLevel::Warn,
                    );
                }
            }
        }
        ScreenAction::OpenWorktreeShell { worktree_path } => {
            // The reviewer's `o` escape hatch: open a shell at the worktree
            // so the user can run their own diff tooling (read-only stays
            // true — maestro itself never edits from the overlay).
            if let Err(err) = app.shell_launcher.open_shell_at(&worktree_path) {
                app.activity_log.push_simple(
                    "INTERACTION".into(),
                    format!("could not open shell at worktree: {err}"),
                    crate::tui::activity_log::LogLevel::Warn,
                );
            }
        }
        ScreenAction::LaunchUnifiedSession(config) => {
            let config = config.with_agent_id(app.selected_agent_id());
            app.pending_commands
                .push(app::TuiCommand::LaunchUnifiedSession(config));
            // Replace the current wizard (PromptInput/IssueBrowser/etc.) with
            // Overview WITHOUT clearing the nav stack. The wizard is current,
            // not on the stack, so the stable anchors below it (Landing,
            // Dashboard) survive — Esc from the post-session Overview pops
            // back through them as the user expects. Wiping the stack
            // (previous behavior) lost the Welcome breadcrumb at every
            // session start. Reported 2026-05-23.
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::LaunchSession(config) => {
            // Interaction launches open a long-lived chat screen instead of
            // queuing a one-shot session. Re-entry reuses any active session
            // for the issue and skips the launch dialog (#738).
            if config.interaction {
                if let Some(issue_number) = config.issue_number {
                    open_interaction_session(
                        app,
                        issue_number,
                        config.produce_pr,
                        config.custom_prompt,
                    );
                    return;
                }
                tracing::warn!("interaction launch without an issue number — ignoring");
                return;
            }
            let config = config.with_agent_id(app.selected_agent_id());
            app.pending_commands
                .push(app::TuiCommand::LaunchSession(config));
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::SendInteractionTurn {
            issue_number,
            prompt,
        } => {
            // #1293: a message still queued (its turn failed, so it was not
            // sent) goes out ahead of this one, never silently dropped.
            let queued = (app.pool.interactive_managed_mut(issue_number))
                .and_then(|managed| managed.session.queued.take());
            let prompt = match queued {
                Some(earlier) if prompt.trim().is_empty() => earlier,
                Some(earlier) => format!("{earlier}\n\n{prompt}"),
                None => prompt,
            };
            let model = app.session_config.default_model.clone();
            app.pending_commands
                .push(app::TuiCommand::SendInteractionTurn {
                    issue_number,
                    prompt,
                    model,
                });
        }
        ScreenAction::QueueInteractionTurn {
            issue_number,
            prompt,
        } => {
            // #1293: one queued message per chat; a second Enter appends.
            if let Some(managed) = app.pool.interactive_managed_mut(issue_number) {
                let queued = &mut managed.session.queued;
                *queued = Some(match queued.take() {
                    Some(earlier) => format!("{earlier}\n\n{prompt}"),
                    None => prompt,
                });
            }
        }
        ScreenAction::ResumeOrLaunchIssue { issue_number } => {
            // Re-entry (#738 AC): a live session holds this issue, so do not
            // spawn a second agent on it (#1268). An interactive one reopens
            // its chat; a one-shot one opens on the Fleet board's row.
            // Otherwise open the normal launch dialog.
            let held = {
                let sessions = app.pool.all_sessions();
                screens::issue_browser::resume::live_session_for_issue(&sessions, issue_number).map(
                    |s| {
                        (
                            s.id,
                            s.session_mode == crate::session::types::SessionMode::Interactive,
                            matches!(s.status, crate::session::types::SessionStatus::Queued),
                        )
                    },
                )
            };
            match held {
                Some((_, true, _)) => open_interaction_session(app, issue_number, false, None),
                Some((session_id, false, queued)) => {
                    open_held_session(app, issue_number, session_id, queued);
                }
                None => {
                    if let Some(browser) = app.screen_state.issue_browser_screen.as_mut() {
                        browser.open_launch_overlay_for_selected();
                    }
                }
            }
        }
        ScreenAction::AdoptSession {
            agent_session_id,
            cwd,
            title,
        } => adopt_external_session(app, agent_session_id, cwd, title),
        ScreenAction::OpenFleetRow { session_id } => open_fleet_row(app, session_id),
        ScreenAction::QuitInteraction { issue_number } => {
            // #949 (spec §4.4): quit = terminate the unified session, THEN
            // wipe the worktree off-thread (#740 safe-gated primitive under
            // #941 spawn_blocking). The screen stays open showing the
            // "wiping worktree…" banner; `Terminated(UserQuit)` + the 500ms
            // auto-nav land with the teardown result.
            if let Some(managed) = app.pool.interactive_managed_mut(issue_number) {
                // Interrupt any in-flight turn before git touches the tree.
                managed.cancel_inflight_turn();
                let _ = managed.session.transition_to(
                    crate::session::types::SessionStatus::Killed,
                    crate::session::transition::TransitionReason::UserKill,
                );
            }
            app.activity_log.emit_interaction(
                &crate::work::activity::InteractionActivity::Closing {
                    issue: issue_number,
                    reason: crate::work::activity::CloseReasonSummary::UserQuit,
                },
            );
            let action = app
                .screen_state
                .interaction_screen
                .as_mut()
                .filter(|screen| screen.is_for_issue(issue_number))
                .map(|screen| screen.begin_quit_teardown());
            if let Some(crate::tui::screens::ScreenAction::LogActivity {
                tag,
                message,
                level,
            }) = action
            {
                app.activity_log.push_simple(tag, message, level);
            }
            // Run the parked wipe under spawn_blocking (#941). The no-wipe
            // skip path parked nothing and already armed the auto-nav timer.
            app.spawn_pending_interaction_teardown();
        }
        ScreenAction::LaunchTeam {
            team_name,
            input,
            max_parallel,
        } => {
            // #881 — replaces the per-level `LaunchSession` fan-out
            // shipped in #877. The dispatcher now hands a built
            // `Scheduler` to `TuiCommand::RunTeam`; the command pump
            // spawns `session::team_runner::run_team` which walks the
            // level DAG with a bounded semaphore. The wizard waits on
            // `TuiDataEvent::TeamLaunchResult` and routes the result
            // back through `apply_launch_result`.
            let app_default_agent = app.selected_agent_id();
            let Some(screen) = app.screen_state.team_wizard_screen.as_mut() else {
                tracing::debug!("LaunchTeam dispatched without an active team wizard");
                return;
            };
            let Some(team) = screen.resolved_teams().get(&team_name).cloned() else {
                screen.apply_launch_result(Err(format!(
                    "Team `{}` no longer in wizard cache",
                    screens::sanitize_for_terminal(&team_name)
                )));
                return;
            };
            let issue_metas = screen.issue_metas().clone();
            match crate::orchestration::scheduler::Scheduler::from_input(
                team,
                input,
                issue_metas,
                max_parallel.max(1),
            ) {
                Ok(scheduler) => {
                    if scheduler.levels().iter().all(|l| l.is_empty()) {
                        screen.apply_launch_result(Err(
                            "Scheduler produced an empty plan".to_string()
                        ));
                        return;
                    }
                    app.pending_commands.push(app::TuiCommand::RunTeam {
                        scheduler: Box::new(scheduler),
                        app_default_agent,
                    });
                }
                Err(e) => {
                    screen.apply_launch_result(Err(format!("Scheduler error: {e}")));
                }
            }
        }
        ScreenAction::LaunchSessions(configs) => {
            // Poka-yoke (#1020/#1024): a 2+ session fan-out never spawns blindly.
            // Interpose the QueueConfirmation review screen (count + list +
            // conflict panel, remove-before-launch); confirming there emits
            // LaunchQueue. A single launch spawns directly.
            if configs.len() >= 2 {
                use crate::work::conflicts::{
                    IssueWithFiles, files_to_modify_from_body, predict_conflicts,
                };
                // Pull each issue's declared file scope from the cache so the
                // conflict panel shows real overlaps, not just "unknown scope".
                let issues: Vec<IssueWithFiles> = configs
                    .iter()
                    .filter_map(|c| {
                        c.issue_number.map(|n| IssueWithFiles {
                            issue_number: n,
                            files_to_modify: app
                                .state
                                .issue_cache
                                .get(&n)
                                .and_then(|iss| files_to_modify_from_body(&iss.body)),
                        })
                    })
                    .collect();
                let report = predict_conflicts(&issues);
                app.screen_state.queue_confirmation_screen = Some(
                    crate::tui::screens::QueueConfirmationScreen::from_session_configs(
                        configs, report,
                    ),
                );
                // navigate_to (not a raw tui_mode set) so Esc/cancel returns to
                // the milestone / issue-browser screen the launch came from.
                app.navigate_to(app::TuiMode::QueueConfirmation);
            } else {
                let agent_id = app.selected_agent_id();
                let configs = configs
                    .into_iter()
                    .map(|config| config.with_agent_id(agent_id.clone()))
                    .collect();
                app.pending_commands
                    .push(app::TuiCommand::LaunchSessions(configs));
                app.tui_mode = app::TuiMode::Dashboard;
            }
        }
        ScreenAction::LaunchPromptSession(config) => {
            let config = config.with_agent_id(app.selected_agent_id());
            app.screen_state.prompt_input_screen = None;
            app.screen_state.adapt_follow_up_screen = None;
            app.pending_commands
                .push(app::TuiCommand::LaunchPromptSession(config));
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::LaunchConflictFix(config) => {
            app.spawn_conflict_fix_session(&config);
            app.completion_summary = None;
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::LaunchCiFix(config) => {
            app.launch_ci_fix_from_review(&config);
            app.screen_state.ci_error_review_screen = None;
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::SkipHollow(session_id) => {
            // #1287: Skip is the choice that dismisses the hollow dialog
            // for good (#890: it must not reopen on the next tick).
            if let Some(session) = app.pool.get_session_mut(session_id) {
                session.hollow_dismissed = true;
            }
            app.screen_state.hollow_retry_screen = None;
            app.navigate_back_or_dashboard();
        }
        ScreenAction::RetryHollow(session_id) => {
            // Queue a retry for the hollow session. By the time the user
            // presses [r] the hollow session has already been moved to
            // `finished`, so `pool.get_active_mut` returns None (#869).
            // Look it up across every bucket via `get_session_mut`.
            let policy = app
                .config
                .as_ref()
                .map(|c| crate::session::retry::RetryPolicy::from_config(&c.sessions));
            let progress = app.progress_tracker.get(&session_id).cloned();
            let retry_payload = policy.and_then(|policy| {
                app.pool.get_session_mut(session_id).map(|session| {
                    let label = crate::tui::app::helpers::session_label(session);
                    let retry = policy.prepare_retry(session, progress.as_ref(), None);
                    let _ = session.transition_to(
                        crate::session::types::SessionStatus::Retrying,
                        TransitionReason::RetryTriggered,
                    );
                    // Mark the original session as user-handled regardless of
                    // whether the Retrying transition was accepted. Without
                    // this the completion pipeline re-opens the same Hollow
                    // modal on the next tick because the source session is
                    // still `status == Completed && is_hollow_completion`.
                    session.hollow_dismissed = true;
                    (retry, label)
                })
            });
            if let Some((retry, label)) = retry_payload {
                app.activity_log.push_simple(
                    label,
                    "Manual retry (hollow completion)".into(),
                    crate::tui::activity_log::LogLevel::Warn,
                );
                app.pending_session_launches.push(retry);
            }
            app.screen_state.hollow_retry_screen = None;
            app.tui_mode = app::TuiMode::Dashboard;
        }
        ScreenAction::FetchPrDetail(pr_number) => {
            let pr = app
                .screen_state
                .pr_review_screen
                .as_ref()
                .and_then(|s| s.find_pr(pr_number));
            if let (Some(pr), Some(ref mut screen)) =
                (pr, app.screen_state.pr_review_screen.as_mut())
            {
                screen.set_pr_detail(pr);
            }
        }
        ScreenAction::SubmitPrReview {
            pr_number,
            event,
            body,
        } => {
            app.pending_commands.push(app::TuiCommand::SubmitPrReview {
                pr_number,
                event,
                body,
            });
        }
        ScreenAction::MergePr {
            pr_number,
            head_sha,
        } => {
            app.pending_commands.push(app::TuiCommand::MergePr {
                pr_number,
                head_sha,
            });
        }
        ScreenAction::RerunFailedChecks { pr_number, run_id } => {
            app.pending_commands
                .push(app::TuiCommand::RerunFailedChecks { pr_number, run_id });
        }
        ScreenAction::OpenIssueWizardForMilestone {
            milestone,
            suggested_blocked_by,
        } => {
            // Reuse an existing wizard if present, otherwise spin one up.
            // Pre-fill milestone + suggested Blocked By so the user can
            // accept/override on the Dependencies step.
            let mut wizard = app
                .screen_state
                .issue_wizard_screen
                .take()
                .unwrap_or_default();
            {
                let payload = wizard.payload_mut();
                payload.milestone = Some(milestone);
                payload.blocked_by = suggested_blocked_by;
            }
            app.screen_state.issue_wizard_screen = Some(wizard);
            app.navigate_to(app::TuiMode::IssueWizard);
        }
        ScreenAction::PushTeamWizard { mode, preselect } => {
            let provider_kind = app
                .config
                .as_ref()
                .map(|c| c.provider.kind)
                .unwrap_or_default();
            let mut screen = screens::TeamWizardScreen::with_entry(provider_kind, mode, preselect);
            populate_team_wizard_data(&mut screen, app.config.as_ref());
            let need_metas_fetch = screen.issue_metas().is_empty();
            app.screen_state.team_wizard_screen = Some(screen);
            app.navigate_to(app::TuiMode::TeamWizard);
            if need_metas_fetch {
                app.pending_commands.push(app::TuiCommand::FetchIssues);
            }
        }
        ScreenAction::StartAdaptPipeline(config) => {
            if let Some(ref mut screen) = app.screen_state.adapt_screen {
                use crate::tui::screens::adapt::types::AdaptStep;
                match screen.step {
                    AdaptStep::Configure | AdaptStep::Scanning => {
                        screen.step = AdaptStep::Scanning;
                        app.pending_commands
                            .push(app::TuiCommand::RunAdaptScan(config));
                    }
                    AdaptStep::Analyzing => {
                        if let Some(profile) = screen.results.profile.clone() {
                            app.pending_commands
                                .push(app::TuiCommand::RunAdaptAnalyze(config, profile));
                        }
                    }
                    AdaptStep::Consolidating => {
                        if let (Some(profile), Some(report)) = (
                            screen.results.profile.clone(),
                            screen.results.report.clone(),
                        ) {
                            app.pending_commands
                                .push(app::TuiCommand::RunAdaptConsolidate(
                                    config, profile, report,
                                ));
                        }
                    }
                    AdaptStep::Planning => {
                        if let (Some(profile), Some(report)) = (
                            screen.results.profile.clone(),
                            screen.results.report.clone(),
                        ) {
                            let prd = screen.results.prd_content.clone();
                            app.pending_commands
                                .push(app::TuiCommand::RunAdaptPlan(config, profile, report, prd));
                        }
                    }
                    AdaptStep::Scaffolding => {
                        if let (Some(profile), Some(report), Some(plan)) = (
                            screen.results.profile.clone(),
                            screen.results.report.clone(),
                            screen.results.plan.clone(),
                        ) {
                            app.pending_commands.push(app::TuiCommand::RunAdaptScaffold(
                                config, profile, report, plan,
                            ));
                        }
                    }
                    AdaptStep::Materializing => {
                        if let (Some(plan), Some(report)) =
                            (screen.results.plan.clone(), screen.results.report.clone())
                        {
                            app.pending_commands
                                .push(app::TuiCommand::RunAdaptMaterialize(plan, report));
                        }
                    }
                    _ => {}
                }
            }
        }
        ScreenAction::OpenBudgetSettings => open_budget_settings(app),
        // #1269: Milestones `R` plans the run; nothing spawns here.
        ScreenAction::PlanRun { milestone } => {
            crate::tui::screens::run_queue::open_run_queue(app, milestone);
        }
        ScreenAction::LaunchQueue(configs) => {
            use crate::work::dependencies::DependencyGraph;
            use crate::work::executor::QueueExecutor;
            use crate::work::queue::WorkQueue;

            let agent_id = app.selected_agent_id();
            let configs: Vec<_> = configs
                .into_iter()
                .map(|config| config.with_agent_id(agent_id.clone()))
                .collect();

            // Build a WorkQueue from the session configs for the executor
            let issue_numbers: Vec<u64> = configs.iter().filter_map(|c| c.issue_number).collect();

            let items = queue_work_items(app, &configs);
            let graph = DependencyGraph::build(&items);

            match WorkQueue::validate_selection(&issue_numbers, &graph) {
                Ok(queue) => {
                    // #1613: a queue run appends its stages to its own
                    // ledger, like a team run.
                    let ledger = crate::work::run_ledger::RunLedger::new(
                        std::path::PathBuf::from(".maestro/runs")
                            .join(format!("{}.jsonl", uuid::Uuid::new_v4())),
                    );
                    let executor = QueueExecutor::new(&queue).with_ledger(ledger, agent_id);
                    app.queue_launch_configs = Some(configs);
                    app.queue_executor = Some(executor);
                    // #1287: a new run starts with no pick, stop or kill.
                    app.screen_state.run_loop = Default::default();
                    app.advance_queue_and_launch();
                    app.completion_summary_dismissed = false;
                    app.tui_mode = app::TuiMode::QueueExecution;
                }
                // #1244: selected issues depend on each other. Launching
                // them all at once would run a dependent before its
                // blocker is done, so nothing starts; the user stays on
                // the review screen and removes one.
                Err(e) => {
                    let message = format!("Queue not started: {e}");
                    app.activity_log.push_simple(
                        "Queue".into(),
                        message.clone(),
                        crate::tui::activity_log::LogLevel::Error,
                    );
                    app.push_toast(
                        crate::tui::ds::toast::Toast::new(
                            crate::tui::ds::toast::Severity::Error,
                            message,
                        ),
                        std::time::Instant::now(),
                    );
                }
            }
        }
    }
}

/// Work items for a LaunchQueue (#1244). Each item keeps its issue (body,
/// labels) from the fetch cache or the Issues browser list, so its
/// `Blocked-by` reaches the dependency graph; an issue in neither falls
/// back to its number and title.
pub(crate) fn queue_work_items(
    app: &app::App,
    configs: &[screens::SessionConfig],
) -> Vec<crate::work::types::WorkItem> {
    configs
        .iter()
        .filter_map(|c| {
            c.issue_number.map(|n| {
                let issue = app.lookup_issue(n).cloned().unwrap_or_else(|| Issue {
                    number: n,
                    title: c.title.clone(),
                    body: String::new(),
                    labels: vec![],
                    state: "open".to_string(),
                    html_url: String::new(),
                    milestone: None,
                    assignees: vec![],
                });
                crate::work::types::WorkItem::from_issue(issue)
            })
        })
        .collect()
}

/// Build the known-agent list visible in the Team Wizard's Compose picker.
/// Unions the team-side agent ids (already extracted into `team_agents`)
/// with the user's `[agents.*]` config — but **excludes** entries flagged
/// `enabled = false` (#806). Pure function; test seam for the disabled-agent
/// filter contract.
pub(crate) fn build_known_agents_from_config(
    mut team_agents: BTreeSet<String>,
    agents: Option<&crate::config::AgentsConfig>,
) -> Vec<String> {
    if let Some(cfg) = agents {
        for (id, entry) in &cfg.entries {
            if entry.enabled {
                team_agents.insert(id.clone());
            }
        }
    }
    team_agents.into_iter().collect()
}

/// Synchronously populate the team-wizard screen with resolved teams, the
/// known-agent set, and a best-effort health-check cache so the Roles step
/// has agents to bind. Real `doctor::run_health_check` async wiring is a
/// follow-up; this seed unblocks the Compose flow today by trusting the
/// user's `[agents.*]` config + the agent IDs referenced in resolved teams.
fn populate_team_wizard_data(
    screen: &mut screens::TeamWizardScreen,
    config: Option<&crate::config::Config>,
) {
    use crate::agent_provider::types::{AgentHealthCheck, AgentProviderId};
    use crate::orchestration::loader::Loader;
    use std::collections::BTreeSet;

    let mut loader = Loader::default_for_cwd();
    // Merge inline `[teams.*]` from maestro.toml — without this the picker
    // shows only built-in + filesystem-tier teams, never project-config teams.
    if let Some(cfg) = config {
        loader = loader.with_project_inline(&cfg.teams);
    }

    let resolved = match loader.resolve() {
        Ok(map) => map,
        Err(e) => {
            tracing::warn!(error = %e, "team_wizard: Loader::resolve failed");
            std::collections::HashMap::new()
        }
    };

    let mut team_agents: BTreeSet<String> = BTreeSet::new();
    for team in resolved.values() {
        for agent in &team.min_agents {
            team_agents.insert(agent.clone());
        }
        for binding in team.bindings.values() {
            if !binding.agent.is_empty() {
                team_agents.insert(binding.agent.clone());
            }
        }
    }
    let known_agents = build_known_agents_from_config(team_agents, config.map(|c| &c.agents));

    let teams: Vec<_> = resolved.into_values().collect();
    screen.apply_resolved_teams(teams);
    let health: Vec<AgentHealthCheck> = known_agents
        .iter()
        .map(|id| AgentHealthCheck {
            provider_id: AgentProviderId::new(id),
            available: true,
            version: None,
            message: "seeded (real health check pending)".into(),
        })
        .collect();
    screen.set_known_agents(known_agents);
    screen.apply_health_check(health);
}

#[cfg(test)]
mod build_known_agents_tests {
    use super::build_known_agents_from_config;
    use crate::config::{AgentConfig, AgentKind, AgentsConfig};
    use std::collections::{BTreeMap, BTreeSet};

    fn mk_agent(kind: AgentKind, enabled: bool) -> AgentConfig {
        AgentConfig {
            kind,
            enabled,
            command: Some("placeholder".into()),
            base_url: None,
            model: None,
            env: BTreeMap::new(),
            extra_args: Vec::new(),
            permission_mode: None,
            allowed_tools: Vec::new(),
            transport: None,
            sandbox: None,
            json: None,
            ephemeral: None,
            profile: None,
            config_overrides: BTreeMap::new(),
            cli_flags: BTreeMap::new(),
            request_timeout_secs: None,
            api_key_env: None,
            allow_remote_auth: None,
            num_ctx: None,
        }
    }

    fn agents_with(entries: Vec<(&str, AgentKind, bool)>) -> AgentsConfig {
        let mut map = BTreeMap::new();
        for (id, kind, enabled) in entries {
            map.insert(id.to_string(), mk_agent(kind, enabled));
        }
        AgentsConfig {
            default: "claude".to_string(),
            entries: map,
        }
    }

    #[test]
    fn excludes_disabled_agents() {
        let cfg = agents_with(vec![
            ("qwen-enabled", AgentKind::Qwen, true),
            ("qwen-disabled", AgentKind::Qwen, false),
        ]);
        let result = build_known_agents_from_config(BTreeSet::new(), Some(&cfg));
        assert!(result.contains(&"qwen-enabled".to_string()));
        assert!(!result.contains(&"qwen-disabled".to_string()));
    }

    #[test]
    fn team_side_agents_pass_through_even_with_disabled_config() {
        let cfg = agents_with(vec![("qwen-disabled", AgentKind::Qwen, false)]);
        let team_agents = BTreeSet::from(["claude".to_string()]);
        let result = build_known_agents_from_config(team_agents, Some(&cfg));
        assert!(result.contains(&"claude".to_string()));
        assert!(!result.contains(&"qwen-disabled".to_string()));
    }

    #[test]
    fn enabled_config_agents_union_with_team_agents() {
        let cfg = agents_with(vec![("qwen-fast", AgentKind::Qwen, true)]);
        let team_agents = BTreeSet::from(["claude".to_string()]);
        let result = build_known_agents_from_config(team_agents, Some(&cfg));
        assert!(result.contains(&"claude".to_string()));
        assert!(result.contains(&"qwen-fast".to_string()));
    }

    #[test]
    fn no_config_returns_team_agents_only() {
        let team_agents = BTreeSet::from(["claude".to_string()]);
        let result = build_known_agents_from_config(team_agents, None);
        assert_eq!(result, vec!["claude".to_string()]);
    }
}

#[cfg(test)]
mod populate_team_wizard_tests {
    use super::{populate_team_wizard_data, screens};
    use crate::config::Config;

    fn config_with_mixed_coder() -> Config {
        let toml = r#"
[project]
repo = "owner/repo"
[sessions]
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[github]
[notifications]
[teams.mixed-coder]
primitive = "pipeline"
min_agents = ["claude", "opencode"]
implementer = "claude"
reviewer = "opencode"
docs = "claude"
"#;
        toml::from_str(toml).expect("parse test config")
    }

    #[test]
    fn inline_config_team_appears_in_resolved_teams() {
        let cfg = config_with_mixed_coder();
        let mut screen = screens::TeamWizardScreen::default();
        populate_team_wizard_data(&mut screen, Some(&cfg));
        assert!(
            screen.resolved_teams().contains_key("mixed-coder"),
            "[teams.mixed-coder] from maestro.toml must surface in the picker; got: {:?}",
            screen.resolved_teams().keys().collect::<Vec<_>>()
        );
    }

    /// #1495 (round 2), the real entry path: the health cache the dispatcher
    /// seeds (`populate_team_wizard_data`) must warn — `? not checked` on
    /// Plan & launch — and Plan `Enter` must still open the launch dialog.
    /// The whole flow runs through `handle_key` + `ui::draw` at 120x30.
    #[tokio::test]
    async fn seeded_health_warns_and_launch_still_opens_the_dialog() {
        use crate::orchestration::dag::{IssueMeta, IssueState};
        use crate::tui::screens::team_wizard::test_helpers::make_issue_meta;
        use crate::tui::screens::team_wizard::types::{
            LaunchInputKind, LaunchPhase, LaunchStep, TeamWizardMode,
        };
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        use std::collections::HashMap;

        let cfg = config_with_mixed_coder();
        let mut app = crate::tui::make_test_app("team-launch-seeded-health");
        let mut screen = screens::TeamWizardScreen::new(Default::default());
        populate_team_wizard_data(&mut screen, Some(&cfg));
        screen.switch_mode(TeamWizardMode::Launch);
        screen.set_launch_team_for_test("mixed-coder");
        screen.set_launch_input_for_test(LaunchInputKind::IssueSet, None);
        screen.set_launch_manual_issues_for_test(vec![10]);
        let metas: HashMap<u64, IssueMeta> =
            [(10, make_issue_meta(10, IssueState::Open, None, &[]))]
                .into_iter()
                .collect();
        screen.apply_issue_metas(metas);
        screen.set_launch_step_for_test(LaunchStep::Plan);
        screen.build_plan_preview_for_test();
        app.tui_mode = crate::tui::app::TuiMode::TeamWizard;
        app.screen_state.team_wizard_screen = Some(screen);

        // The seeded agents show as a warning, not as blockers.
        let mut t = Terminal::new(TestBackend::new(120, 30)).unwrap();
        t.draw(|f| crate::tui::ui::draw(f, &mut app)).unwrap();
        let drawn: String = t
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(drawn.contains("? not checked"), "{drawn}");

        // Plan `Enter` still opens the launch dialog.
        crate::tui::input_handler::handle_key(
            &mut app,
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        )
        .await;
        let s = app.screen_state.team_wizard_screen.as_ref().unwrap();
        assert_eq!(
            s.launch_phase(),
            LaunchPhase::Dialog,
            "launch must not be blocked by the seeded cache"
        );
    }
}

#[cfg(test)]
mod interaction_launch_tests {
    use super::open_interaction_session;
    use crate::provider::types::Issue;
    use crate::tui::app::{self, TuiCommand};

    fn issue(number: u64, title: &str, body: &str) -> Issue {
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

    fn first_turn_prompt(app: &app::App) -> Option<&str> {
        app.pending_commands.iter().find_map(|c| match c {
            TuiCommand::SendInteractionTurn { prompt, .. } => Some(prompt.as_str()),
            _ => None,
        })
    }

    #[test]
    fn first_turn_argv_carries_built_issue_prompt_and_appendix() {
        let mut app = crate::tui::make_test_app("issue-946-first-turn");
        app.state.issue_cache.insert(
            946,
            issue(946, "Build interaction launch", "Acceptance Criteria here"),
        );
        app.pool
            .set_guardrail_prompt("GUARDRAIL: test sentinel".into());

        open_interaction_session(&mut app, 946, false, None);

        let prompt = first_turn_prompt(&app).expect("first turn must be queued for a new session");
        assert!(prompt.contains("946"), "carries issue number");
        assert!(prompt.contains("Build interaction launch"), "carries title");
        assert!(
            prompt.contains("Acceptance Criteria"),
            "carries issue body / AC"
        );
        assert!(
            prompt.contains("GUARDRAIL: test sentinel"),
            "carries the system-prompt appendix"
        );
    }

    #[test]
    fn cache_miss_defers_first_turn_and_enqueues_fetch() {
        // #953: the issue is not in the cache or browser list, so the first
        // turn is deferred and an issue fetch is queued instead of seeding bare
        // dialog text.
        let mut app = crate::tui::make_test_app("issue-953-miss");

        open_interaction_session(&mut app, 953, false, Some("please help".into()));

        assert!(
            first_turn_prompt(&app).is_none(),
            "first turn must be deferred on a cache/browser miss"
        );
        assert!(
            app.pending_commands.iter().any(|c| matches!(
                c,
                TuiCommand::FetchInteractionIssue {
                    issue_number: 953,
                    seed_prompt: Some(p),
                } if p == "please help"
            )),
            "expected a FetchInteractionIssue for #953 carrying the seed prompt"
        );
        let screen = app
            .screen_state
            .interaction_screen
            .as_ref()
            .expect("interaction screen must be open");
        assert_eq!(
            screen.history_len(),
            0,
            "no bare first turn may be seeded on a miss"
        );
    }

    #[test]
    fn resumed_session_does_not_inject_first_turn_prompt() {
        let mut app = crate::tui::make_test_app("issue-946-resumed");
        app.state
            .issue_cache
            .insert(946, issue(946, "Title", "body"));
        // Create an active session first so re-entry is detected as resumed.
        app.pool.create_interaction_session(
            946,
            false,
            "opus".to_string(),
            "orchestrator".to_string(),
            None,
        );

        open_interaction_session(&mut app, 946, false, Some("ignored seed".into()));

        assert!(
            first_turn_prompt(&app).is_none(),
            "resumed session must not queue a first turn"
        );
    }

    #[test]
    fn interaction_header_reflects_selected_non_claude_agent() {
        // #929: with a non-Claude agent selected, the header must show that
        // agent AND its configured model, not a hardcoded "claude" / "opus".
        let mut app = crate::tui::make_test_app("issue-929-header");
        app.config = Some(
            toml::from_str(
                r#"
[project]
repo = "owner/repo"
[sessions]
default_model = "opus"
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[github]
[notifications]
[agents]
default = "claude"
[agents.claude]
kind = "claude"
enabled = true
command = "claude"
[agents.qwen]
kind = "qwen"
enabled = true
command = "qwen"
model = "qwen-2.5"
"#,
            )
            .expect("test config parse"),
        );
        app.selected_agent_id = "qwen".to_string();
        app.state
            .issue_cache
            .insert(929, issue(929, "Multi-provider chat", "body"));

        open_interaction_session(&mut app, 929, false, None);

        let screen = app
            .screen_state
            .interaction_screen
            .as_ref()
            .expect("interaction screen must be open");
        assert_eq!(
            screen.agent_label(),
            "qwen",
            "header must reflect the selected agent, not a hardcoded claude"
        );
        assert_eq!(
            screen.model(),
            "qwen-2.5",
            "header must reflect the agent's configured model, not Claude's opus"
        );
    }
}

#[cfg(test)]
mod queue_confirm_routing_tests {
    use super::handle_screen_action;
    use crate::tui::app::{TuiCommand, TuiMode};
    use crate::tui::screens::{ScreenAction, SessionConfig};

    fn cfg(n: u64) -> SessionConfig {
        SessionConfig {
            issue_number: Some(n),
            title: format!("Issue #{n}"),
            ..SessionConfig::default()
        }
    }

    #[test]
    fn mass_launch_routes_through_queue_confirmation() {
        // Poka-yoke (#1020/#1024): a 2+ fan-out must land on the review screen,
        // not spawn directly.
        let mut app = crate::tui::make_test_app("qc-route-mass");
        handle_screen_action(
            &mut app,
            ScreenAction::LaunchSessions(vec![cfg(1), cfg(2), cfg(3)]),
        );
        assert!(matches!(app.tui_mode, TuiMode::QueueConfirmation));
        assert!(app.screen_state.queue_confirmation_screen.is_some());
        assert!(
            !app.pending_commands
                .iter()
                .any(|c| matches!(c, TuiCommand::LaunchSessions(_))),
            "2+ launch must not fan out directly"
        );
    }

    #[test]
    fn single_launch_spawns_directly() {
        let mut app = crate::tui::make_test_app("qc-route-single");
        handle_screen_action(&mut app, ScreenAction::LaunchSessions(vec![cfg(7)]));
        assert!(matches!(app.tui_mode, TuiMode::Dashboard));
        assert!(app.screen_state.queue_confirmation_screen.is_none());
        assert!(
            app.pending_commands
                .iter()
                .any(|c| matches!(c, TuiCommand::LaunchSessions(_))),
            "single launch spawns directly"
        );
    }

    #[test]
    fn mass_launch_lights_up_conflicts_from_cached_file_scope() {
        use crate::provider::types::Issue;
        let mut app = crate::tui::make_test_app("qc-route-conflict");
        let mk = |n: u64| Issue {
            number: n,
            title: format!("Issue #{n}"),
            body: "## Files to Modify\n- src/shared.rs".to_string(),
            labels: vec![],
            state: "open".to_string(),
            html_url: String::new(),
            milestone: None,
            assignees: vec![],
        };
        app.state.issue_cache.insert(1, mk(1));
        app.state.issue_cache.insert(2, mk(2));
        handle_screen_action(&mut app, ScreenAction::LaunchSessions(vec![cfg(1), cfg(2)]));
        let screen = app
            .screen_state
            .queue_confirmation_screen
            .as_ref()
            .expect("confirmation screen built");
        assert!(
            !screen.conflict_report().is_safe,
            "two issues sharing src/shared.rs must register a conflict"
        );
        assert_eq!(screen.conflict_report().conflicts.len(), 1);
    }
}
