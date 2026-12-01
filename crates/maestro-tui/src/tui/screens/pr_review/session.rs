//! Joins a PR to the maestro session that wrote it (02.12: model, cost, worktree).

use crate::provider::types::PullRequest;
use std::path::PathBuf;

/// The facts the PR screen shows about a maestro session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionLink {
    pub issue_number: u64,
    pub model: String,
    pub cost_usd: f64,
    pub worktree: Option<PathBuf>,
}

/// `maestro/issue-N` → `N`. Any other branch name has no session.
pub fn issue_from_branch(branch: &str) -> Option<u64> {
    let digits = branch.strip_prefix("maestro/issue-")?;
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse().ok()
}

pub fn session_for_pr<'a>(pr: &PullRequest, links: &'a [SessionLink]) -> Option<&'a SessionLink> {
    let issue = issue_from_branch(&pr.head_branch)?;
    links.iter().find(|link| link.issue_number == issue)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(branch: &str) -> PullRequest {
        PullRequest {
            number: 9,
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
            merge_state_status: String::new(),
            review_decision: String::new(),
            checks: vec![],
            head_ref_oid: String::new(),
            created_at: String::new(),
        }
    }

    fn link(issue: u64) -> SessionLink {
        SessionLink {
            issue_number: issue,
            model: "opus".into(),
            cost_usd: 1.25,
            worktree: Some(PathBuf::from("/wt/issue-42")),
        }
    }

    #[test]
    fn pr_session_join() {
        let links = vec![link(42), link(7)];

        let found = session_for_pr(&pr("maestro/issue-42"), &links).expect("session for #42");
        assert_eq!(found.model, "opus");
        assert_eq!(found.cost_usd, 1.25);
        assert_eq!(found.worktree, Some(PathBuf::from("/wt/issue-42")));

        assert_eq!(session_for_pr(&pr("maestro/issue-99"), &links), None);
        assert_eq!(session_for_pr(&pr("feature/login"), &links), None);
        assert_eq!(session_for_pr(&pr("maestro/issue-x"), &links), None);
    }

    #[test]
    fn issue_from_branch_stops_at_first_non_digit() {
        assert_eq!(issue_from_branch("maestro/issue-42-retry"), Some(42));
        assert_eq!(issue_from_branch("maestro/issue-"), None);
    }
}
