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

#[test]
fn failed_write_retry_needs_two_enters_again() {
    let mut s = at_report();
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    assert!(matches!(
        key(&mut s, KeyCode::Enter),
        HealthSideEffect::DispatchPatch { .. }
    ));
    let _ = s.transition(HealthInput::DataPatched(Err(anyhow::anyhow!("403"))));
    // `r` writes nothing: it re-reads the issues, so the write is armed again.
    assert!(!matches!(
        key(&mut s, KeyCode::Char('r')),
        HealthSideEffect::DispatchPatch { .. }
    ));
    assert!(matches!(s.step, HealthStep::Loading { .. }), "{:?}", s.step);
}

#[test]
fn layout_row_is_absent_when_the_layout_changes_nothing() {
    // Already canonical for #1 and #2; only #3 is missing from the graph.
    let mut m = ms(7, "v1.0");
    m.description = "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0 — no dependencies:\n• #1 Issue #1\n• #2 Issue #2\n\nSequence: #1 ∥ #2\n".to_string();
    let issues = vec![
        issue(1, &full_feature_body(&[])),
        issue(2, &full_feature_body(&[])),
        issue(3, &full_feature_body(&[])),
    ];
    let mut s = loading();
    let _ = s.transition(HealthInput::DataFetched(Ok((m, issues))));
    key(&mut s, KeyCode::Enter);
    let HealthStep::Changes { changes, .. } = &s.step else {
        panic!("expected Changes, got {:?}", s.step);
    };
    assert!(changes.iter().all(|c| !c.locked()), "{changes:?}");
    assert_eq!(
        write_description(7, changes),
        "PATCH milestone #7 description · 1 change · issue bodies untouched"
    );
}

fn changes_screen() -> crate::tui::screens::milestone_health::MilestoneHealthScreen {
    let mut sc = crate::tui::screens::milestone_health::MilestoneHealthScreen::new();
    sc.state = at_report();
    key(&mut sc.state, KeyCode::Enter);
    sc
}

fn ev(code: KeyCode, kind: crossterm::event::KeyEventKind) -> crossterm::event::Event {
    let mut k = crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE);
    k.kind = kind;
    crossterm::event::Event::Key(k)
}

#[test]
fn only_key_press_reaches_the_review_screen() {
    use crate::tui::navigation::InputMode;
    use crate::tui::screens::Screen;
    use crossterm::event::KeyEventKind::{Press, Release};
    let mut sc = changes_screen();
    sc.handle_input(&ev(KeyCode::Enter, Press), InputMode::Normal);
    assert!(armed(&sc.state));
    // The release of that same Enter must not commit the write.
    sc.handle_input(&ev(KeyCode::Enter, Release), InputMode::Normal);
    assert!(matches!(sc.state.step, HealthStep::Changes { .. }));
}

#[test]
fn page_keys_disarm_so_any_key_disarm_is_true() {
    use crate::tui::navigation::InputMode;
    use crate::tui::screens::Screen;
    use crossterm::event::KeyEventKind::Press;
    let mut sc = changes_screen();
    sc.handle_input(&ev(KeyCode::Enter, Press), InputMode::Normal);
    assert!(armed(&sc.state));
    sc.handle_input(&ev(KeyCode::PageDown, Press), InputMode::Normal);
    assert!(!armed(&sc.state));
}

#[test]
fn nothing_to_write_does_not_offer_arm_write() {
    use crate::tui::screens::milestone_health::draw::footer_hints;
    let mut sc = changes_screen();
    if let HealthStep::Changes { armed, .. } = &mut sc.state.step {
        armed.block("the description already matches this patch");
    }
    let hints = footer_hints(&sc.state.step);
    assert!(
        hints.iter().all(|(_, a)| !a.contains("arm write")),
        "{hints:?}"
    );
    // Space still works on a blocked write: it is the way out after skipping every row.
    assert!(hints.iter().any(|(k, _)| *k == "Space"), "{hints:?}");
    assert!(hints.iter().any(|(k, _)| *k == "↑/↓"), "{hints:?}");
}

#[test]
fn retry_keeps_the_rows_the_user_skipped() {
    let mut s = at_report();
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Down);
    key(&mut s, KeyCode::Char(' ')); // skip the first fix row
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    let _ = s.transition(HealthInput::DataPatched(Err(anyhow::anyhow!("403"))));
    key(&mut s, KeyCode::Char('r'));
    let HealthStep::Loading {
        milestone: Some(m), ..
    } = &s.step
    else {
        panic!("expected Loading, got {:?}", s.step);
    };
    // The reducer re-reads the issues only; the cached milestone comes back with them.
    let m = m.clone();
    let issues = vec![
        issue(1, &full_feature_body(&[])),
        issue(2, &full_feature_body(&[1])),
        issue(3, &full_feature_body(&[])),
    ];
    let _ = s.transition(HealthInput::DataFetched(Ok((m, issues))));
    key(&mut s, KeyCode::Enter);
    let HealthStep::Changes { changes, .. } = &s.step else {
        panic!("expected Changes, got {:?}", s.step);
    };
    let skipped = changes.iter().filter(|c| !c.accepted).count();
    assert_eq!(skipped, 1, "{changes:?}");
    assert!(!armed(&s));
}

#[test]
fn reopening_after_a_successful_write_starts_with_every_row_accepted() {
    let mut s = at_report();
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Down);
    key(&mut s, KeyCode::Char(' ')); // skip the first fix row
    key(&mut s, KeyCode::Enter);
    key(&mut s, KeyCode::Enter);
    let _ = s.transition(HealthInput::DataPatched(Ok(WriteOutcome::Written)));
    let HealthStep::Result { milestone, .. } = &s.step else {
        panic!("expected Result, got {:?}", s.step);
    };
    let m = milestone.clone();
    key(&mut s, KeyCode::Char('x')); // leave Result
    let HealthStep::Loading { .. } = &s.step else {
        panic!("expected Loading, got {:?}", s.step);
    };
    s.step = HealthStep::Loading {
        label: String::new(),
        milestone: Some(m.clone()),
    };
    let issues = vec![
        issue(1, &full_feature_body(&[])),
        issue(2, &full_feature_body(&[1])),
        issue(3, &full_feature_body(&[])),
    ];
    let _ = s.transition(HealthInput::DataFetched(Ok((m, issues))));
    key(&mut s, KeyCode::Enter);
    let HealthStep::Changes { changes, .. } = &s.step else {
        panic!("expected Changes, got {:?}", s.step);
    };
    assert!(changes.iter().all(|c| c.accepted), "{changes:?}");
}
