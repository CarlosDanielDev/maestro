//! Row facts of the issues browser (#1268): the state glyph, readiness and
//! blockers. `IssueBrowserScreen` computes them when issues or live sessions
//! change, not on every draw (ADR in the PR body).

use crate::milestone_health::dor;
use crate::provider::types::{Issue, MaestroLabel};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowState {
    Running,
    Blocked,
    InProgress,
    PrOpen,
    Free,
}

impl RowState {
    pub(crate) fn glyph(self) -> &'static str {
        match self {
            Self::Running => "●",
            Self::Blocked => "⊘",
            Self::InProgress => "◇",
            Self::PrOpen => "⇡",
            Self::Free => "○",
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Blocked => "blocked",
            Self::InProgress => "in progress",
            Self::PrOpen => "PR open",
            Self::Free => "free",
        }
    }
}

/// The one state a row shows. The most urgent flag wins, in this order:
/// running here, blocked by an open issue, in-progress label, PR open, free.
pub(crate) fn row_state(
    running: bool,
    blocked: bool,
    in_progress: bool,
    pr_open: bool,
) -> RowState {
    if running {
        RowState::Running
    } else if blocked {
        RowState::Blocked
    } else if in_progress {
        RowState::InProgress
    } else if pr_open {
        RowState::PrOpen
    } else {
        RowState::Free
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowInfo {
    pub state: RowState,
    /// Required DOR sections present, out of the total for the issue type.
    pub readiness: (usize, usize),
    /// Declared blockers (labels and body), in issue-number order.
    pub blocked_by: Vec<u64>,
}

/// Readiness as `(sections present, sections required)`, from the same DOR
/// check the launch dialog uses.
pub(crate) fn readiness(issue: &Issue) -> (usize, usize) {
    let dor = dor::check_issue(issue);
    let total = dor::required_sections(dor.issue_type).len();
    let missing = dor
        .missing
        .iter()
        .filter(|m| matches!(m, crate::milestone_health::types::MissingField::Section(_)))
        .count();
    (total - missing, total)
}

/// Facts for one row. `running` says a running session holds the issue.
/// `open_numbers` is the open-issue list the browser holds: a blocker counts
/// only when it is in that list.
pub(crate) fn row_info(issue: &Issue, running: bool, open_numbers: &HashSet<u64>) -> RowInfo {
    let blocked_by = issue.all_blockers();
    let blocked = blocked_by.iter().any(|n| open_numbers.contains(n));
    let in_progress = issue.has_maestro_label(MaestroLabel::InProgress);
    RowInfo {
        // No PR-open source exists in the app yet (pending_prs are failed
        // PR retries), so PrOpen is never set from the screen.
        state: row_state(running, blocked, in_progress, false),
        readiness: readiness(issue),
        blocked_by,
    }
}

#[cfg(test)]
mod tests {
    use super::{RowState, row_state};

    #[test]
    fn issue_row_state_precedence() {
        // (running, blocked, in_progress, pr_open) -> expected
        let cases = [
            ((false, false, false, false), RowState::Free),
            ((false, false, false, true), RowState::PrOpen),
            ((false, false, true, false), RowState::InProgress),
            ((false, false, true, true), RowState::InProgress),
            ((false, true, false, false), RowState::Blocked),
            ((false, true, true, true), RowState::Blocked),
            ((true, false, false, false), RowState::Running),
            ((true, true, true, true), RowState::Running),
            ((true, true, false, false), RowState::Running),
        ];
        for ((running, blocked, in_progress, pr_open), expected) in cases {
            assert_eq!(
                row_state(running, blocked, in_progress, pr_open),
                expected,
                "running={running} blocked={blocked} in_progress={in_progress} pr_open={pr_open}"
            );
        }
    }
}
