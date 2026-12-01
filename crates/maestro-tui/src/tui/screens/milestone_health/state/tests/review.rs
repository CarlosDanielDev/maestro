//! Changes step and stale outcome of Milestone review (#1283).

use super::*;
use crate::milestone_health::generate_patch_with;
use crate::tui::ds::armed::ArmedState;
use crate::tui::screens::milestone_health::changes::write_description;

const GRAPH: &str = "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n• #2 b\n\nSequence: #1 ∥ #2\n";

/// Report step with two fixable anomalies: #2 on the wrong level, #3 missing.
fn at_report() -> HealthScreenState {
    let mut m = ms(7, "v1.0");
    m.description = GRAPH.to_string();
    let issues = vec![
        issue(1, &full_feature_body(&[])),
        issue(2, &full_feature_body(&[1])),
        issue(3, &full_feature_body(&[])),
    ];
    let mut s = loading();
    let _ = s.transition(HealthInput::DataFetched(Ok((m, issues))));
    assert!(matches!(s.step, HealthStep::Report { .. }), "{:?}", s.step);
    s
}

fn key(s: &mut HealthScreenState, code: KeyCode) -> HealthSideEffect {
    s.transition(HealthInput::Key(code))
}

fn armed(s: &HealthScreenState) -> bool {
    matches!(&s.step, HealthStep::Changes { armed, .. } if matches!(armed.state(), ArmedState::Armed(_)))
}

#[test]
fn report_enter_opens_changes_all_accepted() {
    let mut s = at_report();
    assert_eq!(key(&mut s, KeyCode::Enter), HealthSideEffect::None);
    let HealthStep::Changes { changes, armed, .. } = &s.step else {
        panic!("expected Changes, got {:?}", s.step);
    };
    // The locked layout row plus one row per fixable anomaly.
    assert_eq!(changes.len(), 3);
    assert!(changes[0].locked());
    assert!(changes.iter().all(|c| c.accepted));
    assert_eq!(armed.state(), &ArmedState::Ready);
}

#[test]
fn milestone_review_armed_write() {
    let mut s = at_report();
    let report = s.report.clone().unwrap();
    key(&mut s, KeyCode::Enter); // Findings → Changes

    // Space on the locked row does nothing; skip the next change.
    key(&mut s, KeyCode::Char(' '));
    key(&mut s, KeyCode::Down);
    key(&mut s, KeyCode::Char(' '));

    // First ⏎ arms and writes nothing; the button states the count.
    assert_eq!(key(&mut s, KeyCode::Enter), HealthSideEffect::None);
    assert!(armed(&s));
    let HealthStep::Changes { changes, .. } = &s.step else {
        panic!("expected Changes, got {:?}", s.step);
    };
    assert_eq!(
        write_description(7, changes),
        "PATCH milestone #7 description · 2 changes · issue bodies untouched"
    );

    // Any other key disarms, and a fresh ⏎ only arms again.
    assert_eq!(key(&mut s, KeyCode::Up), HealthSideEffect::None);
    assert!(!armed(&s));
    assert_eq!(key(&mut s, KeyCode::Enter), HealthSideEffect::None);

    // Second ⏎ writes the selected changes only, against the diffed text.
    let HealthStep::Report { milestone, issues } = at_report().step else {
        unreachable!()
    };
    let mut mask = vec![true; report.anomalies.len()];
    mask[0] = false;
    let expected_description = generate_patch_with(&milestone, &issues, &report.anomalies, &mask);
    assert_eq!(
        key(&mut s, KeyCode::Enter),
        HealthSideEffect::DispatchPatch {
            milestone_number: 7,
            description: expected_description,
            expected: GRAPH.to_string(),
        }
    );
    assert!(matches!(s.step, HealthStep::Writing { .. }));
}

#[test]
fn changes_esc_disarms_then_goes_back_to_findings() {
    let mut s = at_report();
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    assert!(armed(&s));
    assert_eq!(key(&mut s, KeyCode::Esc), HealthSideEffect::None);
    assert!(!armed(&s));
    assert_eq!(key(&mut s, KeyCode::Esc), HealthSideEffect::None);
    assert!(matches!(s.step, HealthStep::Report { .. }));
}

#[test]
fn stale_write_lands_on_stale_result() {
    let mut s = at_report();
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    let _ = s.transition(HealthInput::DataPatched(Ok(WriteOutcome::Stale)));
    assert!(matches!(
        s.step,
        HealthStep::Result {
            outcome: PatchOutcome::Stale,
            ..
        }
    ));
    // Any key goes back to the list; nothing is retried.
    assert_eq!(
        key(&mut s, KeyCode::Char('r')),
        HealthSideEffect::DispatchFetchMilestones
    );
}
