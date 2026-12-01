//! Groups for the PR list (02.12): what each PR needs next.

use crate::provider::merge_gate::{check_failed, check_running, merge_gate};
use crate::provider::types::PullRequest;

/// List groups, in the order the list shows them.
/// Declaration order is the display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PrGroup {
    ReadyToMerge,
    NeedsYou,
    WaitingOnCi,
    FromOthers,
}

impl PrGroup {
    pub const ALL: [PrGroup; 4] = [
        PrGroup::ReadyToMerge,
        PrGroup::NeedsYou,
        PrGroup::WaitingOnCi,
        PrGroup::FromOthers,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PrGroup::ReadyToMerge => "Ready to merge",
            PrGroup::NeedsYou => "Needs you",
            PrGroup::WaitingOnCi => "Waiting on CI",
            PrGroup::FromOthers => "From others",
        }
    }
}

/// A PR is "ours" when maestro opened it from an `maestro/issue-N` branch.
pub fn is_maestro_branch(pr: &PullRequest) -> bool {
    pr.head_branch.starts_with("maestro/issue-")
}

/// Precedence: a failed check or requested changes needs you first; a
/// running check waits; a PR from someone else is theirs to act on; only a
/// PR with a clean merge gate is ready.
pub fn group_of(pr: &PullRequest) -> PrGroup {
    let running = pr.checks.iter().any(check_running);
    let failed = pr.checks.iter().any(check_failed);
    if failed || pr.review_decision == "CHANGES_REQUESTED" || pr.merge_state_status == "DIRTY" {
        return PrGroup::NeedsYou;
    }
    // No checks yet counts as waiting: GitHub may not have reported them.
    if running || pr.checks.is_empty() {
        return PrGroup::WaitingOnCi;
    }
    if !is_maestro_branch(pr) {
        return PrGroup::FromOthers;
    }
    if merge_gate(pr).is_ok() {
        PrGroup::ReadyToMerge
    } else {
        PrGroup::NeedsYou
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::PrCheck;

    fn pr(branch: &str, checks: &[(&str, &str)]) -> PullRequest {
        PullRequest {
            number: 1,
            title: "t".into(),
            body: String::new(),
            state: "open".into(),
            html_url: String::new(),
            head_branch: branch.into(),
            base_branch: "main".into(),
            author: "bot".into(),
            labels: vec![],
            draft: false,
            mergeable: true,
            additions: 0,
            deletions: 0,
            changed_files: 0,
            merge_state_status: "CLEAN".into(),
            review_decision: String::new(),
            checks: checks
                .iter()
                .map(|(name, conclusion)| PrCheck {
                    name: name.to_string(),
                    status: String::new(),
                    conclusion: conclusion.to_string(),
                    details_url: String::new(),
                })
                .collect(),
            head_ref_oid: String::new(),
            created_at: String::new(),
        }
    }

    #[test]
    fn pr_groups() {
        let mut changes_requested = pr("maestro/issue-1", &[("build", "SUCCESS")]);
        changes_requested.review_decision = "CHANGES_REQUESTED".into();
        let mut draft = pr("maestro/issue-2", &[("build", "SUCCESS")]);
        draft.draft = true;

        let cases: Vec<(&str, PullRequest, PrGroup)> = vec![
            (
                "green maestro PR is ready",
                pr("maestro/issue-3", &[("build", "SUCCESS")]),
                PrGroup::ReadyToMerge,
            ),
            (
                "failed check needs you",
                pr("maestro/issue-4", &[("build", "FAILURE")]),
                PrGroup::NeedsYou,
            ),
            (
                "requested changes need you",
                changes_requested,
                PrGroup::NeedsYou,
            ),
            ("draft maestro PR needs you", draft, PrGroup::NeedsYou),
            (
                "no checks reported yet waits on CI",
                pr("maestro/issue-8", &[]),
                PrGroup::WaitingOnCi,
            ),
            (
                "running check waits on CI",
                pr("maestro/issue-5", &[("build", "")]),
                PrGroup::WaitingOnCi,
            ),
            (
                "failed beats running",
                pr("maestro/issue-6", &[("build", "FAILURE"), ("lint", "")]),
                PrGroup::NeedsYou,
            ),
            (
                "branch not from maestro is from others",
                pr("feature/x", &[("build", "SUCCESS")]),
                PrGroup::FromOthers,
            ),
        ];
        for (why, pr, want) in cases {
            assert_eq!(group_of(&pr), want, "{why}");
        }
    }

    #[test]
    fn group_order_is_ready_needs_waiting_others() {
        assert_eq!(
            PrGroup::ALL,
            [
                PrGroup::ReadyToMerge,
                PrGroup::NeedsYou,
                PrGroup::WaitingOnCi,
                PrGroup::FromOthers,
            ]
        );
    }
}
