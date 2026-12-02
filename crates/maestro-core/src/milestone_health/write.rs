//! The one GitHub write of Milestone review, behind a stale guard (#1283).

use anyhow::Result;

use crate::provider::github::client::RepoProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Written,
    /// The description on GitHub is no longer the one the check diffed;
    /// nothing was written.
    Stale,
}

/// Write `description` to milestone `number` only if its live description
/// still equals `expected` (the text the review diffed against).
pub async fn write_if_unchanged<P: RepoProvider + ?Sized>(
    client: &P,
    number: u64,
    expected: &str,
    description: &str,
) -> Result<WriteOutcome> {
    // ponytail: lists every milestone to read one; a get-by-number call when it shows up in a profile.
    let live = client
        .list_milestones("all")
        .await?
        .into_iter()
        .find(|m| m.number == number)
        .ok_or_else(|| anyhow::anyhow!("milestone #{number} not found on GitHub"))?;
    if live.description != expected {
        return Ok(WriteOutcome::Stale);
    }
    client
        .patch_milestone_description(number, description)
        .await?;
    Ok(WriteOutcome::Written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::github::client::mock::MockGitHubClient;
    use crate::provider::types::Milestone;

    fn mock_with(description: &str) -> MockGitHubClient {
        let mock = MockGitHubClient::new();
        mock.set_milestones(vec![Milestone {
            number: 1,
            title: "v1.0".to_string(),
            description: description.to_string(),
            state: "open".to_string(),
            open_issues: 0,
            closed_issues: 0,
            due_on: None,
            created_at: None,
        }]);
        mock
    }

    #[tokio::test]
    async fn milestone_review_stale_guard() {
        let mock = mock_with("edited on GitHub after the check");
        let out = write_if_unchanged(&mock, 1, "what the check diffed", "new")
            .await
            .unwrap();
        assert_eq!(out, WriteOutcome::Stale);
        assert!(mock.patch_milestone_calls().is_empty());
    }

    #[tokio::test]
    async fn unchanged_description_is_written_once() {
        let mock = mock_with("what the check diffed");
        let out = write_if_unchanged(&mock, 1, "what the check diffed", "new")
            .await
            .unwrap();
        assert_eq!(out, WriteOutcome::Written);
        assert_eq!(mock.patch_milestone_calls(), vec![(1, "new".to_string())]);
    }

    #[tokio::test]
    async fn missing_milestone_is_an_error_and_writes_nothing() {
        let mock = mock_with("x");
        assert!(write_if_unchanged(&mock, 9, "x", "new").await.is_err());
        assert!(mock.patch_milestone_calls().is_empty());
    }
}
