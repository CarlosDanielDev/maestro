//! Groups for the PR list (02.12): what each PR needs next.

use super::session::{SessionLink, session_for_pr};
use crate::provider::merge_gate::{check_failed, check_running, merge_gate};
use crate::provider::types::PullRequest;

/// List groups, in the order the list shows them.
/// Declaration order is the display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PrGroup {
    ReadyToMerge,
    NeedsYou,
    WaitingOnCi,
    StaleMaestro,
    FromOthers,
}

impl PrGroup {
    pub const ALL: [PrGroup; 5] = [
        PrGroup::ReadyToMerge,
        PrGroup::NeedsYou,
        PrGroup::WaitingOnCi,
        PrGroup::StaleMaestro,
        PrGroup::FromOthers,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PrGroup::ReadyToMerge => "Ready to merge",
            PrGroup::NeedsYou => "Needs you",
            PrGroup::WaitingOnCi => "Waiting on CI",
            PrGroup::StaleMaestro => "From maestro (stale)",
            PrGroup::FromOthers => "From others",
        }
    }
}

/// A PR that is not maestro's (a fork, or no session has its number) is
/// still ours to look at when its state needs attention (#1692): a failed
/// check, requested changes or a conflict needs you, whatever wrote it.
/// It is only "From others" when nothing is wrong. A stale `[Maestro]` PR
/// from an earlier run (clean, no live session) groups under its own
/// header so it reads differently from a hand-opened PR; the merge gate
/// still applies to every group.
/// For maestro's own live-session PRs: a failed check or requested changes
/// needs you first; a running check, or no checks yet, waits; only a clean
/// merge gate is ready.
pub fn group_of(pr: &PullRequest, sessions: &[SessionLink]) -> PrGroup {
    let linked = session_for_pr(pr, sessions).is_some();
    let running = pr.checks.iter().any(check_running);
    let failed = pr.checks.iter().any(check_failed);
    if failed || pr.review_decision == "CHANGES_REQUESTED" || pr.merge_state_status == "DIRTY" {
        return PrGroup::NeedsYou;
    }
    if !linked {
        if is_stale_maestro_pr(pr) {
            return PrGroup::StaleMaestro;
        }
        return PrGroup::FromOthers;
    }
    // No checks yet counts as waiting: GitHub may not have reported them.
    if running || pr.checks.is_empty() {
        return PrGroup::WaitingOnCi;
    }
    if merge_gate(pr).is_ok() {
        PrGroup::ReadyToMerge
    } else {
        PrGroup::NeedsYou
    }
}

/// A PR left by an earlier maestro run: same-repo, no live session, and the
/// `[Maestro]` title prefix maestro itself writes. The prefix is text from
/// the title, so it decides nothing about merge rights (#1608).
fn is_stale_maestro_pr(pr: &PullRequest) -> bool {
    !pr.is_cross_repository && pr.title.starts_with("[Maestro]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::PrCheck;

    fn pr(branch: &str, checks: &[(&str, &str)]) -> PullRequest {
        PullRequest {
            is_cross_repository: false,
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
        ];
        for (why, pr, want) in cases {
            assert_eq!(group_of(&pr, &[linked(1)]), want, "{why}");
        }
    }

    fn linked(pr_number: u64) -> SessionLink {
        SessionLink {
            issue_number: pr_number,
            pr_number: Some(pr_number),
            model: "opus".into(),
            cost_usd: 0.0,
            worktree: None,
        }
    }

    fn numbered(number: u64, branch: &str, checks: &[(&str, &str)]) -> PullRequest {
        let mut pr = pr(branch, checks);
        pr.number = number;
        pr
    }

    #[test]
    fn fork_pr_with_maestro_branch_is_from_others() {
        let mut fork = numbered(1, "maestro/issue-1", &[("build", "SUCCESS")]);
        fork.is_cross_repository = true;
        assert_eq!(group_of(&fork, &[linked(1)]), PrGroup::FromOthers);
    }

    #[test]
    fn known_session_pr_keeps_ready_to_merge() {
        let own = numbered(3, "maestro/issue-3", &[("build", "SUCCESS")]);
        assert_eq!(group_of(&own, &[linked(3)]), PrGroup::ReadyToMerge);
    }

    #[test]
    fn unknown_pr_number_is_from_others() {
        let stray = numbered(3, "maestro/issue-3", &[("build", "SUCCESS")]);
        assert_eq!(group_of(&stray, &[linked(4)]), PrGroup::FromOthers);
        assert_eq!(group_of(&stray, &[]), PrGroup::FromOthers);
    }

    #[test]
    fn not_ours_pr_waiting_on_ci_is_from_others() {
        let running = numbered(5, "feature/x", &[("build", "")]);
        assert_eq!(group_of(&running, &[]), PrGroup::FromOthers);
        let no_checks_yet = numbered(6, "feature/y", &[]);
        assert_eq!(group_of(&no_checks_yet, &[]), PrGroup::FromOthers);
    }

    // #1692: state stays visible whatever the provenance.
    #[test]
    fn pr_review_foreign_pr_shows_state() {
        let mut changes = numbered(7, "feature/z", &[("build", "FAILURE")]);
        changes.review_decision = "CHANGES_REQUESTED".into();
        assert_eq!(group_of(&changes, &[]), PrGroup::NeedsYou);
        let mut dirty = numbered(8, "feature/w", &[("build", "SUCCESS")]);
        dirty.merge_state_status = "DIRTY".into();
        assert_eq!(group_of(&dirty, &[]), PrGroup::NeedsYou);
        let mut fork_dirty = numbered(9, "fork/w", &[("build", "FAILURE")]);
        fork_dirty.is_cross_repository = true;
        assert_eq!(group_of(&fork_dirty, &[]), PrGroup::NeedsYou);
    }

    // #1692: a stale `[Maestro]` PR from an earlier run is not "From others".
    #[test]
    fn pr_review_own_prs_not_from_others() {
        let mut stale = numbered(10, "maestro/issue-10", &[("build", "SUCCESS")]);
        stale.title = "[Maestro] #3 Add tests".into();
        assert_eq!(group_of(&stale, &[]), PrGroup::StaleMaestro);
        // A fork with the same prefix is still From others.
        let mut fork_stale = stale.clone();
        fork_stale.is_cross_repository = true;
        assert_eq!(group_of(&fork_stale, &[]), PrGroup::FromOthers);
        // With a live session it follows the normal maestro flow.
        assert_eq!(group_of(&stale, &[linked(10)]), PrGroup::ReadyToMerge);
    }

    #[test]
    fn group_order_is_ready_needs_waiting_stale_others() {
        assert_eq!(
            PrGroup::ALL,
            [
                PrGroup::ReadyToMerge,
                PrGroup::NeedsYou,
                PrGroup::WaitingOnCi,
                PrGroup::StaleMaestro,
                PrGroup::FromOthers,
            ]
        );
    }
}
