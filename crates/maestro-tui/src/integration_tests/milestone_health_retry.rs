//! Integration test for the milestone-health write retry (#1283): a failed
//! write, then `r`, then a second armed write.

use crossterm::event::KeyCode;

use super::milestone_health_wizard::{
    full_feature_body, graph_with_all_at_level_zero, make_issue, ms, run_to_report,
};
use crate::milestone_health::write::WriteOutcome;
use crate::provider::github::client::RepoProvider;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::tui::screens::milestone_health::state::{
    HealthInput, HealthScreenState, HealthSideEffect, HealthStep, PatchOutcome,
};

#[tokio::test]
async fn patch_error_then_retry_then_ok_records_two_patch_calls() {
    let mock = MockGitHubClient::new();
    let issues = vec![
        make_issue(1, full_feature_body(&[])),
        make_issue(2, full_feature_body(&[1])),
    ];
    mock.set_issues(issues.clone());
    let m = ms(1, "v1.0", &graph_with_all_at_level_zero(&[1, 2]));
    mock.set_milestones(vec![m.clone()]);

    let mut state = HealthScreenState::new();
    let issues2 = issues.clone();
    let _ = run_to_report(&mut state, m, issues);
    let _ = state.transition(HealthInput::Key(KeyCode::Enter)); // Findings → Changes
    let _ = state.transition(HealthInput::Key(KeyCode::Enter)); // Changes: arm
    let eff = state.transition(HealthInput::Key(KeyCode::Enter)); // Changes (armed) → Writing
    let (mn, desc) = match eff {
        HealthSideEffect::DispatchPatch {
            milestone_number,
            description,
            ..
        } => (milestone_number, description),
        other => panic!("expected DispatchPatch, got {:?}", other),
    };
    // First attempt fails.
    mock.set_patch_milestone_error("403 forbidden");
    let result = mock.patch_milestone_description(mn, &desc).await;
    assert!(result.is_err());
    let _ = state.transition(HealthInput::DataPatched(Err(result.err().unwrap())));
    assert!(matches!(
        state.step,
        HealthStep::Result {
            outcome: PatchOutcome::Error {
                retryable: true,
                ..
            },
            ..
        }
    ));

    // Retry — `r` writes nothing: it re-reads the issues (the milestone stays
    // cached) and the write is armed again (⏎ ⏎), like the first one.
    mock.clear_patch_milestone_error();
    let eff2 = state.transition(HealthInput::Key(KeyCode::Char('r')));
    assert!(matches!(eff2, HealthSideEffect::DispatchFetchIssues { .. }));
    // The real fetch returns the cached milestone with the fresh issues.
    let HealthStep::Loading {
        milestone: Some(m2),
        ..
    } = &state.step
    else {
        panic!("{:?}", state.step)
    };
    let m2 = m2.clone();
    let _ = state.transition(HealthInput::DataFetched(Ok((m2, issues2))));
    let _ = state.transition(HealthInput::Key(KeyCode::Enter)); // Findings → Changes
    let _ = state.transition(HealthInput::Key(KeyCode::Enter)); // arm
    let eff3 = state.transition(HealthInput::Key(KeyCode::Enter));
    let HealthSideEffect::DispatchPatch {
        milestone_number: mn2,
        description: desc2,
        ..
    } = eff3
    else {
        panic!("expected DispatchPatch after re-arm, got {:?}", eff3);
    };
    mock.patch_milestone_description(mn2, &desc2).await.unwrap();
    let _ = state.transition(HealthInput::DataPatched(Ok(WriteOutcome::Written)));

    assert!(matches!(
        state.step,
        HealthStep::Result {
            outcome: PatchOutcome::Success,
            ..
        }
    ));
    assert_eq!(mock.patch_milestone_calls().len(), 2);
}
