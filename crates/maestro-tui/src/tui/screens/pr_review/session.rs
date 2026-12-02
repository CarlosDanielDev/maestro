//! Joins a PR to the maestro session that wrote it (02.12: model, cost, worktree).

use crate::provider::types::PullRequest;
use std::path::PathBuf;

/// The facts the PR screen shows about a maestro session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionLink {
    pub issue_number: u64,
    pub pr_number: Option<u64>,
    pub model: String,
    pub cost_usd: f64,
    pub worktree: Option<PathBuf>,
}

/// A PR is maestro's only when it is same-repo and its number is the
/// `pr_number` of a session. The branch name is free text from the PR
/// author, so it never decides this.
pub fn session_for_pr<'a>(pr: &PullRequest, links: &'a [SessionLink]) -> Option<&'a SessionLink> {
    if pr.is_cross_repository {
        return None;
    }
    links.iter().find(|link| link.pr_number == Some(pr.number))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(number: u64, is_cross_repository: bool) -> PullRequest {
        PullRequest {
            is_cross_repository,
            number,
            title: "t".into(),
            body: String::new(),
            state: "open".into(),
            html_url: String::new(),
            head_branch: format!("maestro/issue-{number}"),
            base_branch: "main".into(),
            author: "bot".into(),
            labels: vec![],
            draft: false,
            mergeable: true,
            additions: 0,
            deletions: 0,
            changed_files: 0,
            merge_state_status: String::new(),
            review_decision: String::new(),
            checks: vec![],
            head_ref_oid: String::new(),
            created_at: String::new(),
        }
    }

    fn link(pr_number: u64) -> SessionLink {
        SessionLink {
            issue_number: pr_number,
            pr_number: Some(pr_number),
            model: "opus".into(),
            cost_usd: 1.25,
            worktree: Some(PathBuf::from("/wt/issue-42")),
        }
    }

    #[test]
    fn pr_session_join() {
        let links = vec![link(42), link(7)];

        let found = session_for_pr(&pr(42, false), &links).expect("session for PR #42");
        assert_eq!(found.model, "opus");
        assert_eq!(found.cost_usd, 1.25);
        assert_eq!(found.worktree, Some(PathBuf::from("/wt/issue-42")));

        assert_eq!(session_for_pr(&pr(99, false), &links), None);

        // The branch name alone never joins a session: PR #99 on a branch
        // named like session #42 is not that session's PR.
        let mut same_branch_other_pr = pr(99, false);
        same_branch_other_pr.head_branch = "maestro/issue-42".into();
        assert_eq!(session_for_pr(&same_branch_other_pr, &links), None);
    }

    #[test]
    fn fork_pr_has_no_session_link() {
        let links = vec![link(42)];
        assert_eq!(session_for_pr(&pr(42, true), &links), None);
    }

    #[test]
    fn session_without_pr_number_is_not_linked() {
        let mut unlinked = link(42);
        unlinked.pr_number = None;
        assert_eq!(session_for_pr(&pr(42, false), &[unlinked]), None);
    }
}
