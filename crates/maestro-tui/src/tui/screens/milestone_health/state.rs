//! State machine for the milestone health-check wizard (#500).
//!
//! Pure reducer — no I/O, no rendering, no panics. The screen wraps this
//! and converts side effects into `TuiCommand`s.

use crossterm::event::KeyCode;

use crate::milestone_health::report::HealthReport;
use crate::milestone_health::types::GraphAnomaly;
use crate::milestone_health::write::WriteOutcome;
use crate::milestone_health::{analyze, check_issues};
use crate::provider::types::{Issue, Milestone};
use crate::tui::ds::armed::ArmedEnter;
use crate::tui::screens::milestone_health::changes::{
    Change, changes_for, changes_step, layout_changes,
};
use crate::tui::screens::milestone_health::diff::DiffLine;

#[derive(Debug, Clone)]
pub enum HealthStep {
    Picker {
        milestones: Vec<Milestone>,
        selected: usize,
    },
    Loading {
        label: String,
        /// Set when this Loading step is for an issue-fetch initiated from
        /// the picker — caches the user's selection so the dispatch layer
        /// can embed it in the `TuiCommand` instead of re-fetching the
        /// milestone list. `None` when loading the milestone list itself.
        milestone: Option<Milestone>,
    },
    Empty {
        milestone: Milestone,
    },
    Healthy {
        milestone: Milestone,
    },
    Report {
        milestone: Milestone,
        issues: Vec<Issue>,
    },
    /// Per-change selection and the one armed write (#1283). `milestone`
    /// holds the description the check diffed; the write is guarded on it.
    Changes {
        milestone: Milestone,
        issues: Vec<Issue>,
        changes: Vec<Change>,
        cursor: usize,
        /// First ⏎ arms, second ⏎ within the window writes, any other
        /// key disarms. Blocked when the patch changes nothing.
        armed: ArmedEnter,
        proposed: String,
        /// Precomputed before/after diff so the draw doesn't recompute
        /// the LCS on every render frame.
        diff: Vec<DiffLine>,
    },
    Writing {
        milestone: Milestone,
        last_proposed: String,
    },
    Result {
        milestone: Milestone,
        outcome: PatchOutcome,
    },
    /// Terminal state for fetch-side errors (no milestone selected yet).
    /// Distinct from `Result { Error }` so the retry path is unambiguous.
    FetchError {
        message: String,
    },
}

#[derive(Debug, Clone)]
pub enum PatchOutcome {
    Success,
    /// The description changed on GitHub since the check; nothing written.
    Stale,
    Error {
        message: String,
        retryable: bool,
        last_proposed: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct HealthScreenState {
    pub step: HealthStep,
    /// Last computed report — surfaced on Report / Healthy / Empty screens.
    pub report: Option<HealthReport>,
    /// The fixes the user skipped, saved at commit; cleared when the write succeeds or goes Stale, or on leaving Result. With the milestone
    /// they belong to: the next Changes step for it starts with them skipped.
    pub kept_skips: Option<(u64, Vec<GraphAnomaly>)>,
}

impl Default for HealthStep {
    fn default() -> Self {
        Self::Loading {
            label: "Loading milestones…".to_string(),
            milestone: None,
        }
    }
}

#[derive(Debug)]
pub enum HealthInput {
    Key(KeyCode),
    MilestonesLoaded(anyhow::Result<Vec<Milestone>>),
    DataFetched(anyhow::Result<(Milestone, Vec<Issue>)>),
    DataPatched(anyhow::Result<WriteOutcome>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthSideEffect {
    None,
    DispatchFetchMilestones,
    DispatchFetchIssues {
        milestone_number: u64,
        milestone_title: String,
    },
    DispatchPatch {
        milestone_number: u64,
        description: String,
        /// The description the check diffed; the write is skipped when
        /// GitHub no longer has it (stale guard).
        expected: String,
    },
    Pop,
}

fn loading_milestones_step() -> HealthStep {
    HealthStep::Loading {
        label: "Loading milestones…".to_string(),
        milestone: None,
    }
}

impl HealthScreenState {
    pub fn new() -> Self {
        Self {
            step: loading_milestones_step(),
            report: None,
            kept_skips: None,
        }
    }

    /// Drive the state machine. Pure: no I/O, no panics. Returns the
    /// side effect the outer screen should enqueue.
    pub fn transition(&mut self, input: HealthInput) -> HealthSideEffect {
        match (input, &self.step) {
            // --- Loading-for-milestones-list ---
            (HealthInput::MilestonesLoaded(Ok(milestones)), HealthStep::Loading { .. }) => {
                self.step = HealthStep::Picker {
                    milestones,
                    selected: 0,
                };
                HealthSideEffect::None
            }
            (HealthInput::MilestonesLoaded(Err(e)), HealthStep::Loading { .. }) => {
                self.step = HealthStep::FetchError {
                    message: format!("{}", e),
                };
                HealthSideEffect::None
            }

            // --- Picker ---
            (HealthInput::Key(KeyCode::Up | KeyCode::Char('k')), HealthStep::Picker { .. }) => {
                if let HealthStep::Picker { selected, .. } = &mut self.step
                    && *selected > 0
                {
                    *selected -= 1;
                }
                HealthSideEffect::None
            }
            (HealthInput::Key(KeyCode::Down | KeyCode::Char('j')), HealthStep::Picker { .. }) => {
                if let HealthStep::Picker {
                    milestones,
                    selected,
                } = &mut self.step
                    && *selected + 1 < milestones.len()
                {
                    *selected += 1;
                }
                HealthSideEffect::None
            }
            (
                HealthInput::Key(KeyCode::Enter),
                HealthStep::Picker {
                    milestones,
                    selected,
                },
            ) => {
                if let Some(ms) = milestones.get(*selected) {
                    let number = ms.number;
                    let title = ms.title.clone();
                    self.step = HealthStep::Loading {
                        label: format!("Fetching issues for '{}'…", title),
                        milestone: Some(ms.clone()),
                    };
                    HealthSideEffect::DispatchFetchIssues {
                        milestone_number: number,
                        milestone_title: title,
                    }
                } else {
                    HealthSideEffect::None
                }
            }
            (HealthInput::Key(KeyCode::Char('r')), HealthStep::Picker { .. }) => {
                self.step = loading_milestones_step();
                HealthSideEffect::DispatchFetchMilestones
            }
            (HealthInput::Key(KeyCode::Esc | KeyCode::Char('q')), HealthStep::Picker { .. }) => {
                HealthSideEffect::Pop
            }

            // --- Loading-for-issues / generic Loading ---
            (HealthInput::DataFetched(Ok((milestone, issues))), HealthStep::Loading { .. }) => {
                if issues.is_empty() {
                    self.report = Some(HealthReport::default());
                    self.step = HealthStep::Empty { milestone };
                    return HealthSideEffect::None;
                }
                let dor = check_issues(&issues);
                let anomalies = analyze(&milestone.description, &issues);
                let report = HealthReport { dor, anomalies };
                let healthy = report.is_healthy();
                self.report = Some(report);
                self.step = if healthy {
                    HealthStep::Healthy { milestone }
                } else {
                    HealthStep::Report { milestone, issues }
                };
                HealthSideEffect::None
            }
            (HealthInput::DataFetched(Err(e)), HealthStep::Loading { .. }) => {
                self.step = HealthStep::FetchError {
                    message: format!("{}", e),
                };
                HealthSideEffect::None
            }
            (HealthInput::Key(KeyCode::Esc | KeyCode::Char('q')), HealthStep::Loading { .. }) => {
                self.step = loading_milestones_step();
                HealthSideEffect::DispatchFetchMilestones
            }

            // --- Healthy / Empty (terminal-ish; Esc → re-fetch picker) ---
            (HealthInput::Key(_), HealthStep::Healthy { .. } | HealthStep::Empty { .. }) => {
                self.step = loading_milestones_step();
                HealthSideEffect::DispatchFetchMilestones
            }

            // --- Report (Findings) ---
            (HealthInput::Key(KeyCode::Enter), HealthStep::Report { milestone, issues }) => {
                let anomalies = self
                    .report
                    .as_ref()
                    .map(|r| r.anomalies.clone())
                    .unwrap_or_default();
                let mut changes =
                    changes_for(&anomalies, layout_changes(milestone, issues, &anomalies));
                if let Some((number, skipped)) = self.kept_skips.take()
                    && number == milestone.number
                {
                    for c in &mut changes {
                        c.accepted = !c.anomaly.is_some_and(|i| skipped.contains(&anomalies[i]));
                    }
                }
                self.step = changes_step(milestone.clone(), issues.clone(), &anomalies, changes, 0);
                HealthSideEffect::None
            }
            (HealthInput::Key(KeyCode::Esc | KeyCode::Char('q')), HealthStep::Report { .. }) => {
                self.step = loading_milestones_step();
                HealthSideEffect::DispatchFetchMilestones
            }

            // --- Changes — the single GitHub-write gate (armed ⏎) ---
            (HealthInput::Key(key), HealthStep::Changes { .. }) => self.changes_key(key),

            // --- Writing — Esc is intentionally ignored ---
            (HealthInput::Key(_), HealthStep::Writing { .. }) => HealthSideEffect::None,
            (HealthInput::DataPatched(Ok(written)), HealthStep::Writing { milestone, .. }) => {
                self.kept_skips = None; // only a failed write keeps its skips
                self.step = HealthStep::Result {
                    milestone: milestone.clone(),
                    outcome: match written {
                        WriteOutcome::Written => PatchOutcome::Success,
                        WriteOutcome::Stale => PatchOutcome::Stale,
                    },
                };
                HealthSideEffect::None
            }
            (
                HealthInput::DataPatched(Err(e)),
                HealthStep::Writing {
                    milestone,
                    last_proposed,
                },
            ) => {
                let proposed = last_proposed.clone();
                self.step = HealthStep::Result {
                    milestone: milestone.clone(),
                    outcome: PatchOutcome::Error {
                        message: format!("{}", e),
                        retryable: true,
                        last_proposed: proposed,
                    },
                };
                HealthSideEffect::None
            }

            // --- Result ---
            // A failed write is never re-sent by one key: `r` re-reads the
            // issues (the cached milestone is reused) and goes back through
            // Findings, so the write is armed again (⏎ ⏎) like the first
            // one. The fixes the user skipped stay skipped (`kept_skips`).
            (
                HealthInput::Key(KeyCode::Char('r')),
                HealthStep::Result {
                    milestone,
                    outcome:
                        PatchOutcome::Error {
                            retryable: true, ..
                        },
                },
            ) => {
                let m = milestone.clone();
                let (number, title) = (m.number, m.title.clone());
                self.step = HealthStep::Loading {
                    label: format!("Fetching issues for '{}'…", title),
                    milestone: Some(m),
                };
                HealthSideEffect::DispatchFetchIssues {
                    milestone_number: number,
                    milestone_title: title,
                }
            }
            (HealthInput::Key(_), HealthStep::Result { .. } | HealthStep::FetchError { .. }) => {
                self.kept_skips = None;
                self.step = loading_milestones_step();
                HealthSideEffect::DispatchFetchMilestones
            }

            // --- Catch-all: ignore stray data events while we're not
            //     in the matching loading state. Defensive — we've seen
            //     races on rapid Esc + retry sequences.
            _ => HealthSideEffect::None,
        }
    }
}

#[cfg(test)]
mod tests;
