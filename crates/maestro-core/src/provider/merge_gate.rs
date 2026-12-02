//! One merge gate for manual merge (TUI dialog) and auto merge.
//!
//! A pull request may merge only when it is not a draft, does not conflict,
//! and no check has failed or is still running.

use crate::provider::types::{PrCheck, PullRequest};

/// Why a pull request cannot merge yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeBlocker {
    Draft,
    Conflicting,
    CheckFailed(String),
    CheckRunning(String),
    /// GitHub has not reported any check yet, so nothing proves the PR is green.
    NoChecks,
}

/// A check still running has no conclusion yet.
pub fn check_running(check: &PrCheck) -> bool {
    check.conclusion.is_empty()
}

/// A concluded check that did not pass. `NEUTRAL` and `SKIPPED` pass.
pub fn check_failed(check: &PrCheck) -> bool {
    !check.conclusion.is_empty()
        && !matches!(check.conclusion.as_str(), "SUCCESS" | "NEUTRAL" | "SKIPPED")
}

/// `Ok` when the PR may merge; otherwise every blocker, in check order.
pub fn merge_gate(pr: &PullRequest) -> Result<(), Vec<MergeBlocker>> {
    let mut blockers = Vec::new();
    if pr.draft {
        blockers.push(MergeBlocker::Draft);
    }
    if pr.merge_state_status == "DIRTY" {
        blockers.push(MergeBlocker::Conflicting);
    }
    if pr.checks.is_empty() {
        blockers.push(MergeBlocker::NoChecks);
    }
    for check in &pr.checks {
        if check_running(check) {
            blockers.push(MergeBlocker::CheckRunning(check.name.clone()));
        } else if check_failed(check) {
            blockers.push(MergeBlocker::CheckFailed(check.name.clone()));
        }
    }
    if blockers.is_empty() {
        Ok(())
    } else {
        Err(blockers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::PrCheck;

    fn check(name: &str, conclusion: &str) -> PrCheck {
        PrCheck {
            name: name.to_string(),
            status: if conclusion.is_empty() {
                "IN_PROGRESS".into()
            } else {
                "COMPLETED".into()
            },
            conclusion: conclusion.to_string(),
            details_url: String::new(),
        }
    }

    fn pr_with(checks: Vec<PrCheck>) -> PullRequest {
        PullRequest {
            is_cross_repository: false,
            number: 7,
            title: "t".into(),
            body: String::new(),
            state: "open".into(),
            html_url: String::new(),
            head_branch: "maestro/issue-7".into(),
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
            checks,
            head_ref_oid: "abc".into(),
            created_at: String::new(),
        }
    }

    #[test]
    fn merge_gate_reports_failed_and_running_checks() {
        let pr = pr_with(vec![
            check("build", "FAILURE"),
            check("lint", ""),
            check("docs", "SUCCESS"),
        ]);
        assert_eq!(
            merge_gate(&pr),
            Err(vec![
                MergeBlocker::CheckFailed("build".into()),
                MergeBlocker::CheckRunning("lint".into()),
            ])
        );
    }

    #[test]
    fn merge_gate_passes_when_all_checks_succeed_or_are_neutral() {
        let pr = pr_with(vec![check("build", "SUCCESS"), check("docs", "SKIPPED")]);
        assert_eq!(merge_gate(&pr), Ok(()));
    }

    #[test]
    fn merge_gate_blocks_draft_and_conflicting_prs() {
        let mut pr = pr_with(vec![check("build", "SUCCESS")]);
        pr.draft = true;
        pr.merge_state_status = "DIRTY".into();
        assert_eq!(
            merge_gate(&pr),
            Err(vec![MergeBlocker::Draft, MergeBlocker::Conflicting])
        );
    }

    #[test]
    fn merge_gate_blocks_when_no_checks_are_reported() {
        assert_eq!(
            merge_gate(&pr_with(vec![])),
            Err(vec![MergeBlocker::NoChecks])
        );
    }

    #[test]
    fn pr_check_run_id_is_parsed_from_details_url() {
        let mut c = check("build", "FAILURE");
        c.details_url = "https://github.com/o/r/actions/runs/1234567/job/9".into();
        assert_eq!(c.run_id(), Some(1234567));
        c.details_url = "https://example.com/status/1".into();
        assert_eq!(c.run_id(), None);
    }
}
