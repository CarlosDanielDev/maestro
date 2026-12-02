use crate::provider::types::{Issue, Milestone, PrCheck, PullRequest};
use anyhow::{Context, Result};

/// Extract label names from a JSON value containing `{"labels": [{"name": "..."}, ...]}`.
pub(super) fn extract_label_names(v: &serde_json::Value) -> Vec<String> {
    v.get("labels")
        .and_then(|l| l.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|lv| {
                    lv.get("name")
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse JSON output from `gh issue list --json ...`.
pub fn parse_issues_json(json_str: &str) -> Result<Vec<Issue>> {
    let raw: Vec<serde_json::Value> =
        serde_json::from_str(json_str).context("Failed to parse GitHub issues JSON")?;
    let mut issues = Vec::new();
    for v in raw {
        let labels = extract_label_names(&v);

        let milestone = v.get("milestone").and_then(|m| {
            if m.is_null() {
                None
            } else if let Some(n) = m.as_u64() {
                Some(n)
            } else {
                m.get("number").and_then(|n| n.as_u64())
            }
        });

        let assignees: Vec<String> = v
            .get("assignees")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|av| {
                        av.get("login")
                            .and_then(|l| l.as_str())
                            .or_else(|| av.as_str())
                            .map(|s| s.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();

        issues.push(Issue {
            number: v
                .get("number")
                .and_then(|n| n.as_u64())
                .ok_or_else(|| anyhow::anyhow!("Missing 'number' field in issue JSON"))?,
            title: v
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string(),
            body: v
                .get("body")
                .and_then(|b| b.as_str())
                .unwrap_or("")
                .to_string(),
            labels,
            state: v
                .get("state")
                .and_then(|s| s.as_str())
                .unwrap_or("open")
                .to_lowercase(),
            html_url: v
                .get("html_url")
                .or_else(|| v.get("url"))
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string(),
            milestone,
            assignees,
        });
    }
    Ok(issues)
}

/// Parse JSON output from `gh api repos/{owner}/{repo}/milestones`.
pub fn parse_milestones_json(json_str: &str) -> Result<Vec<Milestone>> {
    serde_json::from_str(json_str).context("Failed to parse milestones JSON")
}

fn str_field(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string()
}

/// Parse `statusCheckRollup`. Check runs carry `name`/`status`/`conclusion`;
/// commit status contexts carry `context`/`state` instead, so map `state`
/// onto the same fields.
pub(super) fn parse_status_check_rollup(v: &serde_json::Value) -> Vec<PrCheck> {
    let Some(items) = v.get("statusCheckRollup").and_then(|c| c.as_array()) else {
        return Vec::new();
    };
    items
        .iter()
        .map(|c| {
            let state = str_field(c, "state");
            if state.is_empty() {
                PrCheck {
                    name: str_field(c, "name"),
                    status: str_field(c, "status"),
                    conclusion: str_field(c, "conclusion"),
                    details_url: str_field(c, "detailsUrl"),
                }
            } else {
                let pending = matches!(state.as_str(), "PENDING" | "EXPECTED");
                PrCheck {
                    name: str_field(c, "context"),
                    status: if pending { "IN_PROGRESS" } else { "COMPLETED" }.into(),
                    conclusion: if pending { String::new() } else { state },
                    details_url: str_field(c, "targetUrl"),
                }
            }
        })
        .collect()
}

/// Parse JSON output from `gh pr list --json ...`.
pub fn parse_prs_json(json_str: &str) -> Result<Vec<PullRequest>> {
    let raw: Vec<serde_json::Value> =
        serde_json::from_str(json_str).context("Failed to parse GitHub PRs JSON")?;
    let mut prs = Vec::new();
    for v in raw {
        let labels = extract_label_names(&v);

        let author = v
            .get("author")
            .and_then(|a| {
                if a.is_string() {
                    a.as_str().map(|s| s.to_string())
                } else {
                    a.get("login")
                        .and_then(|l| l.as_str())
                        .map(|s| s.to_string())
                }
            })
            .unwrap_or_default();

        prs.push(PullRequest {
            is_cross_repository: v
                .get("isCrossRepository")
                .and_then(|c| c.as_bool())
                .unwrap_or(false),
            number: v
                .get("number")
                .and_then(|n| n.as_u64())
                .ok_or_else(|| anyhow::anyhow!("Missing 'number' field in PR JSON"))?,
            title: v
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string(),
            body: v
                .get("body")
                .and_then(|b| b.as_str())
                .unwrap_or("")
                .to_string(),
            state: v
                .get("state")
                .and_then(|s| s.as_str())
                .unwrap_or("open")
                .to_lowercase(),
            html_url: v
                .get("url")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string(),
            head_branch: v
                .get("headRefName")
                .and_then(|h| h.as_str())
                .unwrap_or("")
                .to_string(),
            base_branch: v
                .get("baseRefName")
                .and_then(|b| b.as_str())
                .unwrap_or("")
                .to_string(),
            author,
            labels,
            draft: v.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false),
            mergeable: v
                .get("mergeable")
                .and_then(|m| {
                    if m.is_boolean() {
                        m.as_bool()
                    } else {
                        m.as_str().map(|s| s == "MERGEABLE")
                    }
                })
                .unwrap_or(false),
            additions: v.get("additions").and_then(|a| a.as_u64()).unwrap_or(0),
            deletions: v.get("deletions").and_then(|d| d.as_u64()).unwrap_or(0),
            changed_files: v.get("changedFiles").and_then(|c| c.as_u64()).unwrap_or(0),
            merge_state_status: str_field(&v, "mergeStateStatus"),
            review_decision: str_field(&v, "reviewDecision"),
            checks: parse_status_check_rollup(&v),
            head_ref_oid: str_field(&v, "headRefOid"),
            created_at: str_field(&v, "createdAt"),
        });
    }
    Ok(prs)
}

#[cfg(test)]
mod pr_checks_tests {
    use super::*;

    #[test]
    fn parse_prs_json_reads_check_runs_and_status_contexts() {
        let json = r#"[{
            "number": 7,
            "headRefName": "maestro/issue-7",
            "mergeStateStatus": "BLOCKED",
            "reviewDecision": "APPROVED",
            "headRefOid": "abc123",
            "createdAt": "2026-11-30T10:00:00Z",
            "statusCheckRollup": [
                {"name": "build", "status": "COMPLETED", "conclusion": "FAILURE",
                 "detailsUrl": "https://github.com/o/r/actions/runs/88/job/3"},
                {"name": "lint", "status": "IN_PROGRESS", "conclusion": "",
                 "detailsUrl": ""},
                {"context": "ci/legacy", "state": "PENDING", "targetUrl": ""},
                {"context": "ci/docs", "state": "SUCCESS", "targetUrl": ""}
            ]
        }]"#;
        let prs = parse_prs_json(json).expect("valid PR JSON");
        let pr = &prs[0];
        assert_eq!(pr.merge_state_status, "BLOCKED");
        assert_eq!(pr.review_decision, "APPROVED");
        assert_eq!(pr.head_ref_oid, "abc123");
        assert_eq!(pr.created_at, "2026-11-30T10:00:00Z");
        assert_eq!(pr.checks.len(), 4);
        assert_eq!(pr.checks[0].conclusion, "FAILURE");
        assert_eq!(pr.checks[0].run_id(), Some(88));
        assert_eq!(
            pr.checks[1].conclusion, "",
            "running check has no conclusion"
        );
        assert_eq!(pr.checks[2].name, "ci/legacy");
        assert_eq!(
            pr.checks[2].conclusion, "",
            "pending status is still running"
        );
        assert_eq!(pr.checks[3].conclusion, "SUCCESS");
    }

    #[test]
    fn parse_prs_json_without_new_fields_defaults_to_empty() {
        let prs = parse_prs_json(r#"[{"number": 1}]"#).expect("valid PR JSON");
        assert!(prs[0].checks.is_empty());
        assert!(prs[0].merge_state_status.is_empty());
    }

    #[test]
    fn pr_json_fields_request_is_cross_repository() {
        use crate::provider::github::transport::PR_JSON_FIELDS;
        assert!(
            PR_JSON_FIELDS.split(',').any(|f| f == "isCrossRepository"),
            "gh must be asked for isCrossRepository: {PR_JSON_FIELDS}"
        );
    }

    #[test]
    fn parse_prs_reads_is_cross_repository() {
        let json = r#"[
            {"number": 3, "isCrossRepository": true},
            {"number": 4, "isCrossRepository": false},
            {"number": 5}
        ]"#;
        let prs = parse_prs_json(json).expect("valid PR JSON");
        assert!(
            prs[0].is_cross_repository,
            "fork PR must be cross-repository"
        );
        assert!(!prs[1].is_cross_repository);
        assert!(
            !prs[2].is_cross_repository,
            "missing field defaults to false"
        );
    }
}
