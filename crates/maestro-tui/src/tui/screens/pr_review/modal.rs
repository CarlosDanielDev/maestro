//! Write dialogs on the PR screen: merge and re-run. Both are armed writes
//! (`ds::armed`): the first Enter arms, a second Enter within the window commits.

use super::session::{SessionLink, session_for_pr};
use crate::provider::merge_gate::{MergeBlocker, merge_gate};
use crate::provider::types::PullRequest;
use crate::tui::ds::armed::ArmedEnter;

pub enum PrModal {
    Merge(MergeDialog),
    Rerun {
        pr_number: u64,
        run_id: u64,
        armed: ArmedEnter,
    },
}

pub struct MergeDialog {
    pub pr_number: u64,
    pub base: String,
    pub head_sha: String,
    pub blockers: Vec<MergeBlocker>,
    pub armed: ArmedEnter,
}

impl MergeDialog {
    /// Opens the dialog. A PR no session wrote (#1608), a red or running
    /// check, a conflict, a draft or an unknown head commit blocks the write:
    /// Enter does nothing until fixed.
    pub fn open(pr: &PullRequest, sessions: &[SessionLink]) -> Self {
        let blockers = merge_gate(pr).err().unwrap_or_default();
        let mut armed = ArmedEnter::new();
        if let Some(reason) = merge_block_reason(pr, sessions) {
            armed.block(reason);
        }
        Self {
            pr_number: pr.number,
            base: pr.base_branch.clone(),
            head_sha: pr.head_ref_oid.clone(),
            blockers,
            armed,
        }
    }

    pub fn is_blocked(&self) -> bool {
        matches!(
            self.armed.state(),
            crate::tui::ds::armed::ArmedState::Blocked(_)
        )
    }
}

/// Why Merge refuses this PR, or `None` when it may run. A PR that is not
/// maestro's (a fork, or no session has its number) is refused first,
/// whatever its checks say: its title or branch proves nothing (#1608).
pub fn merge_block_reason(pr: &PullRequest, sessions: &[SessionLink]) -> Option<String> {
    if session_for_pr(pr, sessions).is_none() {
        return Some("Blocked: not from a maestro session".to_string());
    }
    let blockers = merge_gate(pr).err().unwrap_or_default();
    blocked_reason(&blockers, &pr.head_ref_oid)
}

/// One line that names every reason the merge cannot run, or `None`.
pub fn blocked_reason(blockers: &[MergeBlocker], head_sha: &str) -> Option<String> {
    let mut parts: Vec<String> = blockers.iter().map(blocker_text).collect();
    if head_sha.is_empty() {
        parts.push("head commit unknown".to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(format!("Blocked: {}", parts.join(", ")))
    }
}

fn blocker_text(blocker: &MergeBlocker) -> String {
    match blocker {
        MergeBlocker::Draft => "draft PR".to_string(),
        MergeBlocker::Conflicting => "merge conflicts".to_string(),
        MergeBlocker::CheckFailed(name) => format!("check {name} failed"),
        MergeBlocker::CheckRunning(name) => format!("check {name} running"),
        MergeBlocker::NoChecks => "no checks reported yet".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_reason_names_every_blocker() {
        let reason = blocked_reason(
            &[
                MergeBlocker::CheckFailed("build".into()),
                MergeBlocker::CheckRunning("lint".into()),
            ],
            "abc",
        );
        assert_eq!(
            reason.as_deref(),
            Some("Blocked: check build failed, check lint running")
        );
    }

    #[test]
    fn blocked_reason_is_none_when_clear() {
        assert_eq!(blocked_reason(&[], "abc"), None);
        assert_eq!(
            blocked_reason(&[], "").as_deref(),
            Some("Blocked: head commit unknown")
        );
    }
}
