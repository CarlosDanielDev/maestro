//! One CI check on a pull request, from `statusCheckRollup`.

use serde::{Deserialize, Serialize};

/// One CI check on a pull request (a check run, or a commit status context).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrCheck {
    pub name: String,
    /// `COMPLETED`, `IN_PROGRESS`, `QUEUED`, ... Empty for a status context.
    #[serde(default)]
    pub status: String,
    /// `SUCCESS`, `FAILURE`, `CANCELLED`, ... Empty while the check runs.
    #[serde(default)]
    pub conclusion: String,
    /// Link to the check run. Its run id is the number after `/runs/`.
    #[serde(default)]
    pub details_url: String,
}

impl PrCheck {
    /// Actions run id parsed from `details_url`, if the check is a workflow run.
    pub fn run_id(&self) -> Option<u64> {
        self.details_url
            .split("/runs/")
            .nth(1)?
            .split('/')
            .next()?
            .parse()
            .ok()
    }
}
