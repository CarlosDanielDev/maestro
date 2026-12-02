//! Changes step of Milestone review (#1283): one row per change the patch
//! makes, Space to skip one, and an armed ⏎ (`ArmedEnter`) that writes the
//! rest.

use std::time::Instant;

use crossterm::event::KeyCode;

use crate::milestone_health::generate_patch_with;
use crate::milestone_health::patch::is_selectable;
use crate::milestone_health::types::GraphAnomaly;
use crate::provider::types::{Issue, Milestone};
use crate::tui::ds::armed::{ArmedEnter, EnterOutcome};
use crate::tui::screens::milestone_health::diff::diff_lines;
use crate::tui::screens::milestone_health::format::anomaly as format_anomaly;
use crate::tui::screens::milestone_health::state::{
    HealthScreenState, HealthSideEffect, HealthStep,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Index into the report's anomalies; `None` for the layout row.
    pub anomaly: Option<usize>,
    pub label: String,
    pub accepted: bool,
}

impl Change {
    /// The layout row is always applied: Space does nothing.
    pub fn locked(&self) -> bool {
        self.anomaly.is_none()
    }
}

/// Whether the patch rewrites the graph layout even with every fix skipped.
pub fn layout_changes(milestone: &Milestone, issues: &[Issue], anomalies: &[GraphAnomaly]) -> bool {
    let none = vec![false; anomalies.len()];
    generate_patch_with(milestone, issues, anomalies, &none) != milestone.description
}

/// The locked layout row (only when the layout changes), then one row per
/// anomaly the user may skip.
pub fn changes_for(anomalies: &[GraphAnomaly], layout_changes: bool) -> Vec<Change> {
    let layout = Change {
        anomaly: None,
        label: "graph layout: heading, level lines, Sequence line".to_string(),
        accepted: true,
    };
    layout_changes
        .then_some(layout)
        .into_iter()
        .chain(
            anomalies
                .iter()
                .enumerate()
                .filter(|(_, a)| is_selectable(a))
                .map(|(i, a)| Change {
                    anomaly: Some(i),
                    label: format_anomaly(a),
                    accepted: true,
                }),
        )
        .collect()
}

pub fn accepted_count(changes: &[Change]) -> usize {
    changes.iter().filter(|c| c.accepted).count()
}

/// The exact write, with the change count, for the `ArmedBar`.
pub fn write_description(milestone_number: u64, changes: &[Change]) -> String {
    let n = accepted_count(changes);
    let noun = if n == 1 { "change" } else { "changes" };
    format!("PATCH milestone #{milestone_number} description · {n} {noun} · issue bodies untouched")
}

/// Build the Changes step: the patch with only the accepted changes, and
/// its diff against the description the check read.
pub fn changes_step(
    milestone: Milestone,
    issues: Vec<Issue>,
    anomalies: &[GraphAnomaly],
    changes: Vec<Change>,
    cursor: usize,
) -> HealthStep {
    let mut accepted = vec![true; anomalies.len()];
    for c in &changes {
        if let Some(i) = c.anomaly {
            accepted[i] = c.accepted;
        }
    }
    let proposed = generate_patch_with(&milestone, &issues, anomalies, &accepted);
    let diff = diff_lines(&milestone.description, &proposed);
    let mut armed = ArmedEnter::new();
    if proposed == milestone.description {
        armed.block("the description already matches this patch");
    }
    HealthStep::Changes {
        milestone,
        issues,
        changes,
        cursor,
        armed,
        proposed,
        diff,
    }
}

impl HealthScreenState {
    /// App tick: an armed write whose window passed goes back to ready.
    pub fn tick(&mut self, now: Instant) {
        if let HealthStep::Changes { armed, .. } = &mut self.step {
            armed.tick(now);
        }
    }

    /// Any key, PgUp and PgDn included, takes an armed write back.
    pub fn disarm(&mut self) {
        if let HealthStep::Changes { armed, .. } = &mut self.step {
            armed.disarm();
        }
    }

    pub(super) fn changes_key(&mut self, key: KeyCode) -> HealthSideEffect {
        let anomalies = self
            .report
            .as_ref()
            .map(|r| r.anomalies.clone())
            .unwrap_or_default();
        let HealthStep::Changes {
            milestone,
            issues,
            changes,
            cursor,
            armed,
            proposed,
            ..
        } = &mut self.step
        else {
            return HealthSideEffect::None;
        };

        if key == KeyCode::Enter {
            if armed.on_enter(Instant::now()) != EnterOutcome::Commit {
                return HealthSideEffect::None;
            }
            let skipped = changes
                .iter()
                .filter(|c| !c.accepted)
                .filter_map(|c| c.anomaly.map(|i| anomalies[i].clone()))
                .collect();
            let kept = (milestone.number, skipped);
            let effect = HealthSideEffect::DispatchPatch {
                milestone_number: milestone.number,
                description: proposed.clone(),
                expected: milestone.description.clone(),
            };
            self.step = HealthStep::Writing {
                milestone: milestone.clone(),
                last_proposed: proposed.clone(),
            };
            self.kept_skips = Some(kept);
            return effect;
        }
        // Any other key while armed only disarms.
        if armed.remaining(Instant::now()).is_some() {
            armed.disarm();
            return HealthSideEffect::None;
        }

        match key {
            KeyCode::Up | KeyCode::Char('k') => *cursor = cursor.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') if *cursor + 1 < changes.len() => *cursor += 1,
            KeyCode::Char(' ') => {
                if let Some(c) = changes.get_mut(*cursor).filter(|c| !c.locked()) {
                    c.accepted = !c.accepted;
                    self.step = changes_step(
                        milestone.clone(),
                        std::mem::take(issues),
                        &anomalies,
                        std::mem::take(changes),
                        *cursor,
                    );
                }
            }
            KeyCode::Esc => {
                self.step = HealthStep::Report {
                    milestone: milestone.clone(),
                    issues: std::mem::take(issues),
                };
            }
            _ => {}
        }
        HealthSideEffect::None
    }
}
