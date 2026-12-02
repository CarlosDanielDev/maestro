//! #1615: the list of every `TuiMode`. Help tests that must cover all
//! screens iterate `every_mode`; `every_mode_is_listed` fails when a
//! variant is missing from it.

use crate::tui::app::{SessionView, TuiMode};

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
