use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub use super::terms::{
    provider_display_name, provider_issue_label_lowercase, provider_issue_label_plural,
    provider_milestone_label,
};

mod pr_check;
pub use pr_check::PrCheck;

static BLOCKED_BY_RE: OnceLock<regex::Regex> = OnceLock::new();

fn blocked_by_regex() -> &'static regex::Regex {
    BLOCKED_BY_RE.get_or_init(|| regex::Regex::new(r"(?i)blocked-by:\s*#(\d+)").unwrap())
}

/// Which code hosting provider is configured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    #[default]
    Github,
    /// Azure DevOps provider.
    AzureDevops,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Priority {
    P0 = 0,
    P1 = 1,
    #[default]
    P2 = 2,
}

impl Priority {
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "priority:P0" => Some(Self::P0),
            "priority:P1" => Some(Self::P1),
            "priority:P2" => Some(Self::P2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaestroLabel {
    Ready,
    InProgress,
    Done,
    Failed,
}

impl MaestroLabel {
    #[allow(dead_code)]
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "maestro:ready" => Some(Self::Ready),
            "maestro:in-progress" => Some(Self::InProgress),
            "maestro:done" => Some(Self::Done),
            "maestro:failed" => Some(Self::Failed),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "maestro:ready",
            Self::InProgress => "maestro:in-progress",
            Self::Done => "maestro:done",
            Self::Failed => "maestro:failed",
        }
    }
}

impl std::str::FromStr for MaestroLabel {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_str_opt(s).ok_or(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    Orchestrator,
    Vibe,
}

impl SessionMode {
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "mode:orchestrator" => Some(Self::Orchestrator),
            "mode:vibe" => Some(Self::Vibe),
            _ => None,
        }
    }

    pub fn as_config_str(&self) -> &'static str {
        match self {
            Self::Orchestrator => "orchestrator",
            Self::Vibe => "vibe",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
    pub state: String,
    pub html_url: String,
    #[serde(default)]
    pub milestone: Option<u64>,
    #[serde(default)]
    pub assignees: Vec<String>,
}

impl Issue {
    /// Extract the priority from labels. Defaults to P2.
    pub fn priority(&self) -> Priority {
        self.labels
            .iter()
            .find_map(|l| Priority::from_label(l))
            .unwrap_or_default()
    }

    /// Extract the maestro session mode from labels.
    pub fn session_mode(&self) -> Option<SessionMode> {
        self.labels.iter().find_map(|l| SessionMode::from_label(l))
    }

    /// Extract `blocked-by:#N` dependencies from labels.
    pub fn blocked_by_from_labels(&self) -> Vec<u64> {
        self.labels
            .iter()
            .filter_map(|l| {
                l.strip_prefix("blocked-by:#")
                    .and_then(|n| n.parse::<u64>().ok())
            })
            .collect()
    }

    /// Extract `blocked-by: #N` from issue body text (case-insensitive).
    pub fn blocked_by_from_body(&self) -> Vec<u64> {
        blocked_by_regex()
            .captures_iter(&self.body)
            .filter_map(|cap| cap[1].parse::<u64>().ok())
            .collect()
    }

    /// All blocking issue numbers (union of labels + body, deduplicated).
    pub fn all_blockers(&self) -> Vec<u64> {
        let mut blockers = self.blocked_by_from_labels();
        blockers.extend(self.blocked_by_from_body());
        blockers.sort_unstable();
        blockers.dedup();
        blockers
    }

    #[allow(dead_code)]
    pub fn has_maestro_label(&self, label: MaestroLabel) -> bool {
        self.labels.iter().any(|l| l == label.as_str())
    }

    /// Build a prompt for an unattended Claude session working on this issue.
    pub fn unattended_prompt(&self) -> String {
        format!(
            "Work on GitHub issue #{}.\n\nTitle: {}\n\nDescription:\n{}\n\n\
             IMPORTANT: You are running in unattended mode (no human at the terminal). \
             Do NOT use AskUserQuestion or ask for clarification — make your best judgment \
             and proceed autonomously. Read relevant source files first, then implement \
             the required changes.",
            self.number, self.title, self.body
        )
    }

    /// Build a prompt for an Interaction/Chat session on this issue (#1758):
    /// a human is at the terminal and can answer questions.
    pub fn interactive_prompt(&self) -> String {
        format!(
            "Work on GitHub issue #{}.\n\nTitle: {}\n\nDescription:\n{}\n\n{} \
             Read relevant source files first, then implement the required changes.",
            self.number,
            self.title,
            self.body,
            crate::prompts::INTERACTIVE_NOTICE
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Milestone {
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub state: String,
    #[serde(default)]
    pub open_issues: u32,
    #[serde(default)]
    pub closed_issues: u32,
    /// Due date as GitHub returns it (ISO 8601, e.g. `2026-12-05T08:00:00Z`).
    #[serde(default)]
    pub due_on: Option<String>,
    /// Creation time as GitHub returns it (ISO 8601, e.g. `2026-11-01T08:00:00Z`).
    #[serde(default)]
    pub created_at: Option<String>,
}

/// A pull request from a repository provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: String,
    pub html_url: String,
    pub head_branch: String,
    pub base_branch: String,
    pub author: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub mergeable: bool,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub changed_files: u64,
    /// `mergeStateStatus` from gh (CLEAN, BLOCKED, BEHIND, DIRTY, ...). Empty when not fetched.
    #[serde(default)]
    pub merge_state_status: String,
    /// `reviewDecision` from gh (APPROVED, CHANGES_REQUESTED, REVIEW_REQUIRED). Empty when none.
    #[serde(default)]
    pub review_decision: String,
    /// `statusCheckRollup` from gh: one entry per check run or commit status.
    #[serde(default)]
    pub checks: Vec<PrCheck>,
    #[serde(default)]
    pub head_ref_oid: String,
    #[serde(default)]
    pub created_at: String,
    /// `isCrossRepository` from gh: true for a PR opened from a fork.
    #[serde(default)]
    pub is_cross_repository: bool,
}

/// CI check status for a pull request or branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CiStatus {
    /// Checks are still running.
    Pending,
    /// All checks passed.
    Passed,
    /// One or more checks failed.
    Failed { summary: String },
    /// No CI checks configured on this repo/branch.
    NoneConfigured,
}

/// Status of an individual CI check run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus {
    #[serde(alias = "QUEUED", alias = "queued")]
    Queued,
    #[serde(alias = "IN_PROGRESS", alias = "in_progress")]
    InProgress,
    #[serde(alias = "COMPLETED", alias = "completed")]
    Completed,
    #[serde(alias = "WAITING", alias = "waiting")]
    Waiting,
    #[serde(alias = "PENDING", alias = "pending")]
    Pending,
    #[serde(alias = "REQUESTED", alias = "requested")]
    Requested,
    #[serde(other)]
    #[default]
    Unknown,
}

/// Conclusion of a completed CI check run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckConclusion {
    #[serde(alias = "SUCCESS", alias = "success")]
    Success,
    #[serde(alias = "FAILURE", alias = "failure")]
    Failure,
    #[serde(alias = "NEUTRAL", alias = "neutral")]
    Neutral,
    #[serde(alias = "CANCELLED", alias = "cancelled")]
    Cancelled,
    #[serde(alias = "TIMED_OUT", alias = "timed_out")]
    TimedOut,
    #[serde(alias = "ACTION_REQUIRED", alias = "action_required")]
    ActionRequired,
    #[serde(alias = "SKIPPED", alias = "skipped")]
    Skipped,
    #[serde(alias = "STALE", alias = "stale")]
    Stale,
    #[serde(alias = "STARTUP_FAILURE", alias = "startup_failure")]
    StartupFailure,
    /// Check not yet completed or unrecognized conclusion.
    #[serde(other)]
    #[default]
    None,
}

/// Granular detail for a single CI check run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRun {
    pub name: String,
    pub status: CheckStatus,
    pub conclusion: CheckConclusion,
    pub started_at: Option<DateTime<Utc>>,
    pub elapsed_secs: Option<u64>,
}

/// Pull request merge strategy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MergeMethod {
    Merge,
    #[default]
    Squash,
    Rebase,
}

impl MergeMethod {
    pub fn flag(&self) -> &'static str {
        match self {
            Self::Merge => "--merge",
            Self::Squash => "--squash",
            Self::Rebase => "--rebase",
        }
    }
}

/// The type of review action to submit on a pull request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    #[default]
    Comment,
}

impl ReviewEvent {
    pub fn as_gh_arg(&self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::RequestChanges => "request-changes",
            Self::Comment => "comment",
        }
    }

    #[allow(dead_code)] // Reason: used by PR review screen rendering
    pub fn label(&self) -> &'static str {
        match self {
            Self::Approve => "Approve",
            Self::RequestChanges => "Request Changes",
            Self::Comment => "Comment",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Comment => Self::Approve,
            Self::Approve => Self::RequestChanges,
            Self::RequestChanges => Self::Comment,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            Self::Comment => Self::RequestChanges,
            Self::Approve => Self::Comment,
            Self::RequestChanges => Self::Approve,
        }
    }
}

#[cfg(test)]
mod tests;
