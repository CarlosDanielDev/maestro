//! #1615: the list of every `TuiMode`. Help tests that must cover all
//! screens iterate `every_mode`; `every_mode_is_listed` fails when a
//! variant is missing from it.

use std::collections::HashMap;

use uuid::Uuid;

use crate::tui::app::{App, SessionView, TuiMode};
use crate::tui::help::shown_groups;
use crate::tui::navigation::keymap::{KeyBindingGroup, mode_keymap};
use crate::tui::screens::ci_error_review::{CiErrorReviewScreen, CiErrorReviewState, FetchPhase};
use crate::tui::screens::home::{HomeScreen, ProjectInfo};
use crate::tui::screens::network::{NetworkScreen, NoProbe};
use crate::tui::screens::{
    AdaptFollowUpScreen, HollowRetryScreen, InteractionScreen, IssueBrowserScreen,
    IssueWizardScreen, LandingScreen, MilestoneWizardScreen, ProjectStatsScreen, PromptInputScreen,
    QueueConfirmationScreen, ReleaseNotesScreen, SettingsScreen, TeamWizardScreen,
};
use crate::tui::widgets::decision_card::Cost;

/// Every `TuiMode`, one entry per variant and one per `Session` view.
/// `variant_index` has no `_` arm, so a new variant stops this file from
/// compiling until it gets an index; `every_mode_is_listed` then fails
/// until `every_mode` lists it too.
pub(super) fn every_mode() -> Vec<TuiMode> {
    let nil = uuid::Uuid::nil();
    let mut modes = vec![
        TuiMode::DependencyGraph,
        TuiMode::Dashboard,
        TuiMode::Landing,
        TuiMode::IssueBrowser,
        TuiMode::MilestoneView,
        TuiMode::PromptInput,
        TuiMode::Interaction,
        TuiMode::CompletionSummary,
        TuiMode::ContinuousPause,
        TuiMode::QueueConfirmation,
        TuiMode::QueueExecution,
        TuiMode::HollowRetry,
        TuiMode::Sanitize,
        TuiMode::Settings,
        TuiMode::SessionSwitcher,
        TuiMode::AdaptWizard,
        TuiMode::PrReview,
        TuiMode::ReleaseNotes,
        TuiMode::Network,
        TuiMode::IssueWizard,
        TuiMode::MilestoneWizard,
        TuiMode::ProjectStats,
        TuiMode::ConfirmKill(nil),
        TuiMode::ConfirmExit,
        TuiMode::SessionSummary,
        TuiMode::AdaptFollowUp,
        TuiMode::Prd,
        TuiMode::Roadmap,
        TuiMode::BypassWarning,
        TuiMode::MilestoneHealth,
        TuiMode::CiErrorReview,
        TuiMode::TeamWizard,
        TuiMode::BudgetPreSpawn { session_id: nil },
        TuiMode::AdoptPicker,
        TuiMode::FleetBoard,
    ];
    for (view, _, _) in SessionView::ALL {
        modes.push(TuiMode::Session { id: nil, view });
    }
    modes
}

/// The index of `mode`'s variant, in `every_mode` order. No `_` arm.
fn variant_index(mode: &TuiMode) -> usize {
    match mode {
        TuiMode::DependencyGraph => 0,
        TuiMode::Dashboard => 1,
        TuiMode::Landing => 2,
        TuiMode::IssueBrowser => 3,
        TuiMode::MilestoneView => 4,
        TuiMode::PromptInput => 5,
        TuiMode::Interaction => 6,
        TuiMode::CompletionSummary => 7,
        TuiMode::ContinuousPause => 8,
        TuiMode::QueueConfirmation => 9,
        TuiMode::QueueExecution => 10,
        TuiMode::HollowRetry => 11,
        TuiMode::Sanitize => 12,
        TuiMode::Settings => 13,
        TuiMode::SessionSwitcher => 14,
        TuiMode::AdaptWizard => 15,
        TuiMode::PrReview => 16,
        TuiMode::ReleaseNotes => 17,
        TuiMode::Network => 18,
        TuiMode::IssueWizard => 19,
        TuiMode::MilestoneWizard => 20,
        TuiMode::ProjectStats => 21,
        TuiMode::ConfirmKill(_) => 22,
        TuiMode::ConfirmExit => 23,
        TuiMode::SessionSummary => 24,
        TuiMode::AdaptFollowUp => 25,
        TuiMode::Prd => 26,
        TuiMode::Roadmap => 27,
        TuiMode::BypassWarning => 28,
        TuiMode::MilestoneHealth => 29,
        TuiMode::CiErrorReview => 30,
        TuiMode::TeamWizard => 31,
        TuiMode::BudgetPreSpawn { .. } => 32,
        TuiMode::Session { .. } => 33,
        TuiMode::AdoptPicker => 34,
        TuiMode::FleetBoard => 35,
    }
}

#[test]
fn every_mode_is_listed() {
    let mut seen = [false; 36];
    for mode in every_mode() {
        seen[variant_index(&mode)] = true;
    }
    let missing: Vec<usize> = (0..seen.len()).filter(|i| !seen[*i]).collect();
    assert!(
        missing.is_empty(),
        "variants not in every_mode: {missing:?}"
    );
}

/// The screen `ui.rs` would show for `mode`, put into `app` so that
/// `active_screen_bindings` reads it. The `match` has no `_` arm: a new
/// variant stops this file compiling until it is named here.
fn install_screen(app: &mut App, mode: TuiMode) {
    let state = &mut app.screen_state;
    match mode {
        TuiMode::Dashboard => {
            state.home_screen = Some(HomeScreen::new(
                ProjectInfo {
                    repo: "owner/repo".to_string(),
                    branch: "main".to_string(),
                    username: None,
                },
                vec![],
                vec![],
            ));
        }
        TuiMode::Landing => state.landing_screen = Some(LandingScreen::new()),
        TuiMode::IssueBrowser => {
            state.issue_browser_screen = Some(IssueBrowserScreen::new(vec![]));
        }
        TuiMode::IssueWizard => state.issue_wizard_screen = Some(IssueWizardScreen::new()),
        TuiMode::MilestoneView => {
            state.milestone_screen =
                Some(crate::tui::screens::milestone::MilestoneScreen::new(vec![]));
        }
        TuiMode::MilestoneWizard => {
            state.milestone_wizard_screen = Some(MilestoneWizardScreen::new());
        }
        TuiMode::TeamWizard => {
            state.team_wizard_screen = Some(TeamWizardScreen::new(Default::default()));
        }
        TuiMode::ProjectStats => {
            state.project_stats_screen = Some(ProjectStatsScreen::new());
        }
        TuiMode::PromptInput => state.prompt_input_screen = Some(PromptInputScreen::new()),
        TuiMode::QueueConfirmation => {
            let report = maestro_core::work::conflicts::ConflictReport {
                conflicts: vec![],
                unknown_scope_issues: vec![],
                is_safe: true,
            };
            state.queue_confirmation_screen = Some(QueueConfirmationScreen::new(
                vec![],
                &HashMap::new(),
                report,
            ));
        }
        TuiMode::Sanitize => {
            state.sanitize_screen = Some(crate::tui::screens::sanitize::SanitizeScreen::new(
                Default::default(),
            ));
        }
        TuiMode::Settings => {
            let config: crate::config::Config = toml::from_str(SETTINGS_TOML).unwrap();
            state.settings_screen = Some(SettingsScreen::new(
                config,
                crate::flags::store::FeatureFlags::default(),
            ));
        }
        TuiMode::PrReview => {
            state.pr_review_screen = Some(crate::tui::screens::pr_review::PrReviewScreen::new());
        }
        TuiMode::HollowRetry => {
            state.hollow_retry_screen = Some(HollowRetryScreen::new(
                Uuid::nil(),
                "S-help".to_string(),
                (1, 1),
                crate::tui::screens::hollow_retry::HollowEvidence {
                    cost_usd: 0.0,
                    files_touched: 0,
                    tool_calls: false,
                    elapsed_secs: Some(9),
                },
                Cost::Paid { est: 0.5, cap: 5.0 },
            ));
        }
        TuiMode::AdaptFollowUp => {
            state.adapt_follow_up_screen =
                Some(AdaptFollowUpScreen::new("S-help".to_string(), vec![]));
        }
        TuiMode::AdaptWizard => {
            state.adapt_screen = Some(crate::tui::screens::adapt::AdaptScreen::new());
        }
        TuiMode::ReleaseNotes => state.release_notes_screen = Some(ReleaseNotesScreen::new()),
        TuiMode::Network => state.network_screen = Some(NetworkScreen::new(&NoProbe)),
        TuiMode::CiErrorReview => {
            state.ci_error_review_screen = Some(CiErrorReviewScreen::new(CiErrorReviewState {
                pr_number: 1,
                issue_number: 1,
                branch: "b".to_string(),
                failed_check_names: vec![],
                planned_gate_cmd: None,
                fetch: FetchPhase::Loading,
            }));
        }
        TuiMode::Interaction => state.interaction_screen = Some(InteractionScreen::new()),
        // No `active_screen` arm: the app shows registry rows only here.
        TuiMode::DependencyGraph
        | TuiMode::CompletionSummary
        | TuiMode::ContinuousPause
        | TuiMode::QueueExecution
        | TuiMode::SessionSwitcher
        | TuiMode::ConfirmKill(_)
        | TuiMode::ConfirmExit
        | TuiMode::SessionSummary
        | TuiMode::Prd
        | TuiMode::Roadmap
        | TuiMode::BypassWarning
        | TuiMode::MilestoneHealth
        | TuiMode::BudgetPreSpawn { .. }
        | TuiMode::Session { .. }
        | TuiMode::AdoptPicker
        | TuiMode::FleetBoard => {}
    }
}

/// The rows the app's Help shows on `mode`: the screen's own key list (as
/// `ui.rs` collects it), then the registry rows, through `shown_groups`.
pub(super) fn real_help_rows(mode: TuiMode) -> Vec<KeyBindingGroup> {
    let mut app = crate::tui::make_test_app("help-real-rows");
    install_screen(&mut app, mode);
    app.tui_mode = mode;
    let screen_bindings = crate::tui::ui::active_screen_bindings(&app);
    shown_groups(&mode_keymap(mode, None, &screen_bindings, false).help_groups)
}

/// The `[project]`..`[tui.layout]` sections the Settings screen needs, as
/// in `snapshot_tests/settings_layout_parity.rs`.
const SETTINGS_TOML: &str = concat!(
    "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
    "[sessions]\n",
    "[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n",
    "[github]\n",
    "[notifications]\nslack_webhook_url = \"\"\n",
    "[tui.layout]\nmode = \"vertical\"\ndensity = \"default\"\npreview_ratio = 50\nactivity_log_height = 25\n",
);
