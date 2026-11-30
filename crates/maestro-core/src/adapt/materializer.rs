use std::collections::{HashMap, HashSet};

use anyhow::Context;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use super::types::*;
use crate::provider::{CreateOutcome, RepoProvider, types::ProviderKind};

const DEFAULT_LABEL_COLOR: &str = "EDEDED";

const STANDARD_LABEL_COLORS: &[(&str, &str)] = &[
    ("enhancement", "A2EEEF"),
    ("bug", "D73A4A"),
    ("documentation", "0075CA"),
    ("testing", "BFD4F2"),
    ("tech-debt", "D4C5F9"),
    ("chore", "EDEDED"),
    ("type:feature", "1D76DB"),
    ("type:bug", "D93F0B"),
    ("type:docs", "0075CA"),
    ("type:chore", "EDEDED"),
    ("priority:P0", "B60205"),
    ("priority:P1", "D93F0B"),
    ("priority:P2", "FBCA04"),
    ("maestro:ready", "0E8A16"),
    ("maestro:in-progress", "F9D0C4"),
    ("maestro:done", "0E8A16"),
    ("maestro:failed", "D93F0B"),
];

fn color_for_label(name: &str) -> &str {
    STANDARD_LABEL_COLORS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
        .unwrap_or(DEFAULT_LABEL_COLOR)
}

#[async_trait]
pub trait PlanMaterializer: Send + Sync {
    async fn materialize(
        &self,
        plan: &AdaptPlan,
        report: &AdaptReport,
        dry_run: bool,
    ) -> anyhow::Result<MaterializeResult>;
}

pub struct RepoMaterializer<'a> {
    provider: &'a dyn RepoProvider,
    provider_kind: ProviderKind,
    cancel: CancellationToken,
}

impl<'a> RepoMaterializer<'a> {
    pub fn new(provider_kind: ProviderKind, provider: &'a dyn RepoProvider) -> Self {
        Self {
            provider,
            provider_kind,
            cancel: CancellationToken::new(),
        }
    }

    /// Stop between items once `cancel` fires (#1281): the write in flight
    /// finishes, nothing after it starts, and the result lists what was
    /// written.
    pub fn with_cancel(mut self, cancel: CancellationToken) -> Self {
        self.cancel = cancel;
        self
    }

    /// Ensure all labels referenced in the plan (and tech-debt catalog) exist on
    /// the target repo. Creates missing labels with standard or default colors.
    async fn ensure_labels(&self, plan: &AdaptPlan, report: &AdaptReport) -> anyhow::Result<()> {
        let mut needed: HashSet<String> = plan
            .milestones
            .iter()
            .flat_map(|m| &m.issues)
            .flat_map(|i| &i.labels)
            .cloned()
            .collect();

        if !report.tech_debt_items.is_empty() {
            needed.insert("tech-debt".to_string());
            needed.insert("enhancement".to_string());
        }

        if needed.is_empty() {
            return Ok(());
        }

        let existing = self.provider.list_labels().await?;
        let existing_names: HashSet<&str> = existing.iter().map(|l| l.as_str()).collect();

        for label in &needed {
            if !existing_names.contains(label.as_str()) {
                let color = color_for_label(label);
                self.provider
                    .create_label(label, color)
                    .await
                    .with_context(|| format!("Failed to create label '{}'", label))?;
            }
        }

        Ok(())
    }
}

#[async_trait]
impl PlanMaterializer for RepoMaterializer<'_> {
    async fn materialize(
        &self,
        plan: &AdaptPlan,
        report: &AdaptReport,
        dry_run: bool,
    ) -> anyhow::Result<MaterializeResult> {
        if dry_run {
            return Ok(build_dry_run_result(plan));
        }

        let mut out = MaterializeResult {
            milestones_created: Vec::new(),
            issues_created: Vec::new(),
            issues_skipped: Vec::new(),
            tech_debt_issue: None,
            dry_run: false,
        };
        match self.write_all(plan, report, &mut out).await {
            Ok(()) => Ok(out),
            // #1281: not atomic. A failed create keeps what was written.
            Err(source) => Err(PartialMaterialize {
                written: out,
                source,
            }
            .into()),
        }
    }
}

impl RepoMaterializer<'_> {
    /// The writes, in order; `out` holds every item created so far, also
    /// when a later create fails.
    async fn write_all(
        &self,
        plan: &AdaptPlan,
        report: &AdaptReport,
        out: &mut MaterializeResult,
    ) -> anyhow::Result<()> {
        // Ensure all labels exist before creating issues (#348)
        self.ensure_labels(plan, report).await?;

        let mut title_to_number: HashMap<String, u64> = HashMap::new();

        for milestone in &plan.milestones {
            if self.cancel.is_cancelled() {
                break;
            }
            let ms_outcome = self
                .provider
                .create_milestone(&milestone.title, &milestone.description)
                .await?;
            let ms_number = ms_outcome.number();
            let ms_reused = ms_outcome.is_existed();

            out.milestones_created.push(CreatedMilestone {
                number: ms_number,
                title: milestone.title.clone(),
                reused: ms_reused,
            });

            for issue in &milestone.issues {
                if self.cancel.is_cancelled() {
                    break;
                }
                let body = resolve_blocked_by(
                    self.provider_kind,
                    &issue.body,
                    &issue.blocked_by_titles,
                    &title_to_number,
                );

                let outcome = self
                    .provider
                    .create_issue(&issue.title, &body, &issue.labels, Some(ms_number))
                    .await?;
                let issue_number = outcome.number();
                // Keep the mapping populated for downstream blocked_by
                // resolution even when the issue already existed.
                title_to_number.insert(issue.title.clone(), issue_number);

                match outcome {
                    CreateOutcome::Created(_) => {
                        out.issues_created.push(CreatedIssue {
                            number: issue_number,
                            title: issue.title.clone(),
                            milestone_number: Some(ms_number),
                        });
                    }
                    CreateOutcome::Existed { .. } => {
                        out.issues_skipped.push(SkippedIssue {
                            number: issue_number,
                            title: issue.title.clone(),
                            reason: SkipReason::DuplicateTitle,
                        });
                    }
                }
            }
        }

        // Generate tech debt catalog issue (#95)
        out.tech_debt_issue = if !report.tech_debt_items.is_empty() && !self.cancel.is_cancelled() {
            let body = build_tech_debt_catalog_body(&report.tech_debt_items);
            let first_ms = out.milestones_created.first().map(|m| m.number);
            let outcome = self
                .provider
                .create_issue(
                    "chore: Tech debt catalog",
                    &body,
                    &["tech-debt".to_string(), "enhancement".to_string()],
                    first_ms,
                )
                .await?;
            match outcome {
                CreateOutcome::Created(number) => Some(CreatedIssue {
                    number,
                    title: "chore: Tech debt catalog".into(),
                    milestone_number: first_ms,
                }),
                CreateOutcome::Existed { number, .. } => {
                    out.issues_skipped.push(SkippedIssue {
                        number,
                        title: "chore: Tech debt catalog".into(),
                        reason: SkipReason::DuplicateTitle,
                    });
                    None
                }
            }
        } else {
            None
        };
        Ok(())
    }
}

/// A failed materialize that already wrote some items (#1281). Carried as
/// the `anyhow::Error`, so callers can `downcast_ref` it to list them.
#[derive(Debug)]
pub struct PartialMaterialize {
    pub written: MaterializeResult,
    pub source: anyhow::Error,
}

impl std::fmt::Display for PartialMaterialize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let w = &self.written;
        write!(
            f,
            "{:#} (written before the failure: {} milestones, {} issues)",
            self.source,
            w.milestones_created.len(),
            w.issues_created.len() + usize::from(w.tech_debt_issue.is_some())
        )
    }
}

impl std::error::Error for PartialMaterialize {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.source.as_ref())
    }
}

fn build_dry_run_result(plan: &AdaptPlan) -> MaterializeResult {
    let mut milestones = Vec::new();
    let mut issues = Vec::new();
    let mut counter = 0u64;

    for milestone in &plan.milestones {
        counter += 1;
        let ms_num = counter;
        milestones.push(CreatedMilestone {
            number: ms_num,
            title: milestone.title.clone(),
            reused: false,
        });
        for issue in &milestone.issues {
            counter += 1;
            issues.push(CreatedIssue {
                number: counter,
                title: issue.title.clone(),
                milestone_number: Some(ms_num),
            });
        }
    }

    MaterializeResult {
        milestones_created: milestones,
        issues_created: issues,
        issues_skipped: Vec::new(),
        tech_debt_issue: None,
        dry_run: true,
    }
}

fn resolve_blocked_by(
    provider_kind: ProviderKind,
    body: &str,
    blocked_by_titles: &[String],
    title_to_number: &HashMap<String, u64>,
) -> String {
    if blocked_by_titles.is_empty() {
        return body.to_string();
    }

    let references: Vec<String> = blocked_by_titles
        .iter()
        .map(|title| {
            if let Some(num) = title_to_number.get(title) {
                match provider_kind {
                    ProviderKind::Github => format!("- #{} {}", num, title),
                    ProviderKind::AzureDevops => {
                        // Reason: Azure DevOps has no native "blocked by" field in
                        // the RepoProvider create_issue surface. Keep the human
                        // `#N` line for existing GitHub-style section parsers and add
                        // `blocked-by: #N` so provider-neutral work-item parsing can
                        // reconstruct the dependency graph from the description.
                        format!("- #{} {} (blocked-by: #{})", num, title, num)
                    }
                }
            } else {
                format!("- {}", title)
            }
        })
        .collect();

    let blocked_section = format!("\n\n## Blocked By\n\n{}", references.join("\n"));

    // If body already has a Blocked By section, replace it
    if let Some(idx) = body.find("## Blocked By") {
        let before = &body[..idx];
        // Find next section or end
        let after = &body[idx..];
        let end = after[14..] // skip "## Blocked By\n"
            .find("## ")
            .map(|i| idx + 14 + i)
            .unwrap_or(body.len());
        format!("{}{}{}", before.trim_end(), blocked_section, &body[end..])
    } else {
        format!("{}{}", body, blocked_section)
    }
}

pub fn build_tech_debt_catalog_body(items: &[TechDebtItem]) -> String {
    let mut sections: Vec<(TechDebtSeverity, Vec<&TechDebtItem>)> = vec![
        (TechDebtSeverity::Critical, vec![]),
        (TechDebtSeverity::High, vec![]),
        (TechDebtSeverity::Medium, vec![]),
        (TechDebtSeverity::Low, vec![]),
    ];

    for item in items {
        for (sev, items_vec) in &mut sections {
            if *sev == item.severity {
                items_vec.push(item);
                break;
            }
        }
    }

    let mut body = String::from(
        "## Tech Debt Catalog\n\nAutomated catalog generated by `maestro adapt`. Items are ordered by severity.\n",
    );

    for (severity, items_vec) in &sections {
        if items_vec.is_empty() {
            continue;
        }

        let label = match severity {
            TechDebtSeverity::Critical => "Critical",
            TechDebtSeverity::High => "High",
            TechDebtSeverity::Medium => "Medium",
            TechDebtSeverity::Low => "Low",
        };

        body.push_str(&format!("\n### {}\n", label));
        for item in items_vec {
            let cat = format!("{:?}", item.category);
            body.push_str(&format!(
                "- [ ] **[{}]** `{}` — {} **Fix:** {}\n",
                cat, item.location, item.description, item.suggested_fix
            ));
        }
    }

    body.push_str(&format!(
        "\n---\n*Generated by `maestro adapt` on {}*\n",
        chrono::Utc::now().format("%Y-%m-%d")
    ));

    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::{
        CheckRun, CiStatus, Issue, MergeMethod, Milestone, PullRequest, ReviewEvent,
    };
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone)]
    struct CreateIssueRecord {
        title: String,
        body: String,
        labels: Vec<String>,
        milestone: Option<u64>,
    }

    #[derive(Debug, Default)]
    struct FakeState {
        labels: Vec<String>,
        list_labels_calls: u32,
        list_labels_error: Option<String>,
        create_label_calls: Vec<(String, String)>,
        create_label_error: Option<String>,
        existing_milestones: Vec<Milestone>,
        created_milestones: Vec<Milestone>,
        create_milestone_calls: Vec<(String, String)>,
        milestone_counter: u64,
        existing_issues: Vec<Issue>,
        created_issues: Vec<Issue>,
        create_issue_calls: Vec<CreateIssueRecord>,
        issue_counter: u64,
        /// Fired by the first `create_issue` (#1281 cancel test).
        cancel_on_create_issue: Option<CancellationToken>,
        /// The n-th new `create_issue` call fails (#1281 partial test).
        fail_create_issue_at: Option<usize>,
    }

    #[derive(Clone, Default)]
    struct FakeProvider {
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeProvider {
        fn new() -> Self {
            Self::default()
        }

        fn set_labels(&self, labels: Vec<String>) {
            self.state.lock().unwrap().labels = labels;
        }

        fn set_list_labels_error(&self, msg: &str) {
            self.state.lock().unwrap().list_labels_error = Some(msg.to_string());
        }

        fn set_create_label_error(&self, msg: &str) {
            self.state.lock().unwrap().create_label_error = Some(msg.to_string());
        }

        fn list_labels_call_count(&self) -> u32 {
            self.state.lock().unwrap().list_labels_calls
        }

        fn create_label_calls(&self) -> Vec<(String, String)> {
            self.state.lock().unwrap().create_label_calls.clone()
        }

        fn set_existing_milestones(&self, milestones: Vec<Milestone>) {
            self.state.lock().unwrap().existing_milestones = milestones;
        }

        fn create_milestone_calls(&self) -> Vec<(String, String)> {
            self.state.lock().unwrap().create_milestone_calls.clone()
        }

        fn set_existing_issues(&self, issues: Vec<Issue>) {
            self.state.lock().unwrap().existing_issues = issues;
        }

        fn create_issue_calls(&self) -> Vec<CreateIssueRecord> {
            self.state.lock().unwrap().create_issue_calls.clone()
        }
    }

    fn issue_by_title<'a>(issues: &'a [Issue], title: &str) -> Option<&'a Issue> {
        issues.iter().find(|issue| issue.title == title)
    }

    fn milestone_by_title<'a>(milestones: &'a [Milestone], title: &str) -> Option<&'a Milestone> {
        milestones.iter().find(|milestone| milestone.title == title)
    }

    #[async_trait]
    impl RepoProvider for FakeProvider {
        async fn list_issues(&self, _labels: &[&str]) -> anyhow::Result<Vec<Issue>> {
            let state = self.state.lock().unwrap();
            let mut issues = state.existing_issues.clone();
            issues.extend(state.created_issues.clone());
            drop(state);
            Ok(issues)
        }

        async fn list_issues_by_milestone(&self, _milestone: &str) -> anyhow::Result<Vec<Issue>> {
            Ok(Vec::new())
        }

        async fn list_milestones(&self, _state: &str) -> anyhow::Result<Vec<Milestone>> {
            let state = self.state.lock().unwrap();
            let mut milestones = state.existing_milestones.clone();
            milestones.extend(state.created_milestones.clone());
            drop(state);
            Ok(milestones)
        }

        async fn get_issue(&self, number: u64) -> anyhow::Result<Issue> {
            self.list_issues(&[])
                .await?
                .into_iter()
                .find(|issue| issue.number == number)
                .ok_or_else(|| anyhow::anyhow!("issue {number} not found"))
        }

        async fn add_label(&self, _issue_number: u64, _label: &str) -> anyhow::Result<()> {
            Ok(())
        }

        async fn remove_label(&self, _issue_number: u64, _label: &str) -> anyhow::Result<()> {
            Ok(())
        }

        async fn create_pr(
            &self,
            _issue_number: u64,
            _title: &str,
            _body: &str,
            _head_branch: &str,
            _base_branch: &str,
        ) -> anyhow::Result<u64> {
            anyhow::bail!("create_pr is not used by materializer tests")
        }

        async fn list_prs_for_branch(&self, _head_branch: &str) -> anyhow::Result<Vec<u64>> {
            Ok(Vec::new())
        }

        async fn create_milestone(
            &self,
            title: &str,
            description: &str,
        ) -> anyhow::Result<CreateOutcome> {
            let mut state = self.state.lock().unwrap();
            if let Some(milestone) = milestone_by_title(&state.existing_milestones, title)
                .or_else(|| milestone_by_title(&state.created_milestones, title))
            {
                return Ok(CreateOutcome::Existed {
                    number: milestone.number,
                    state: milestone.state.clone(),
                });
            }

            state.milestone_counter += 1;
            let number = state.milestone_counter;
            state
                .create_milestone_calls
                .push((title.to_string(), description.to_string()));
            state.created_milestones.push(Milestone {
                number,
                title: title.to_string(),
                description: description.to_string(),
                state: "open".to_string(),
                open_issues: 0,
                closed_issues: 0,
                due_on: None,
                created_at: None,
            });
            drop(state);
            Ok(CreateOutcome::Created(number))
        }

        async fn create_issue(
            &self,
            title: &str,
            body: &str,
            labels: &[String],
            milestone: Option<u64>,
        ) -> anyhow::Result<CreateOutcome> {
            let mut state = self.state.lock().unwrap();
            if let Some(issue) = issue_by_title(&state.existing_issues, title)
                .or_else(|| issue_by_title(&state.created_issues, title))
            {
                return Ok(CreateOutcome::Existed {
                    number: issue.number,
                    state: issue.state.clone(),
                });
            }

            if state.fail_create_issue_at == Some(state.create_issue_calls.len() + 1) {
                anyhow::bail!("HTTP 502 from the fake provider");
            }
            if let Some(token) = state.cancel_on_create_issue.take() {
                token.cancel();
            }
            state.issue_counter += 1;
            let number = state.issue_counter;
            state.create_issue_calls.push(CreateIssueRecord {
                title: title.to_string(),
                body: body.to_string(),
                labels: labels.to_vec(),
                milestone,
            });
            state.created_issues.push(Issue {
                number,
                title: title.to_string(),
                body: body.to_string(),
                labels: labels.to_vec(),
                state: "open".to_string(),
                html_url: format!("https://example.invalid/issues/{number}"),
                milestone,
                assignees: Vec::new(),
            });
            drop(state);
            Ok(CreateOutcome::Created(number))
        }

        async fn list_open_prs(&self) -> anyhow::Result<Vec<PullRequest>> {
            Ok(Vec::new())
        }

        async fn get_pr(&self, _number: u64) -> anyhow::Result<PullRequest> {
            anyhow::bail!("get_pr is not used by materializer tests")
        }

        async fn submit_pr_review(
            &self,
            _pr_number: u64,
            _event: ReviewEvent,
            _body: &str,
        ) -> anyhow::Result<()> {
            Ok(())
        }

        async fn list_labels(&self) -> anyhow::Result<Vec<String>> {
            let mut state = self.state.lock().unwrap();
            state.list_labels_calls += 1;
            if let Some(err) = state.list_labels_error.clone() {
                anyhow::bail!(err);
            }
            Ok(state.labels.clone())
        }

        async fn create_label(&self, name: &str, color: &str) -> anyhow::Result<()> {
            let mut state = self.state.lock().unwrap();
            if let Some(err) = state.create_label_error.clone() {
                anyhow::bail!(err);
            }
            state
                .create_label_calls
                .push((name.to_string(), color.to_string()));
            if !state.labels.iter().any(|label| label == name) {
                state.labels.push(name.to_string());
            }
            drop(state);
            Ok(())
        }

        async fn patch_milestone_description(
            &self,
            _milestone_number: u64,
            _description: &str,
        ) -> anyhow::Result<()> {
            Ok(())
        }

        async fn ci_status_for_branch(&self, _branch: &str) -> anyhow::Result<CiStatus> {
            Ok(CiStatus::NoneConfigured)
        }

        async fn ci_status_for_pr(&self, _pr_number: u64) -> anyhow::Result<CiStatus> {
            Ok(CiStatus::NoneConfigured)
        }

        async fn ci_check_runs_for_pr(&self, _pr_number: u64) -> anyhow::Result<Vec<CheckRun>> {
            Ok(Vec::new())
        }

        async fn ci_logs_for_check(&self, _check_id: &str) -> anyhow::Result<String> {
            Ok(String::new())
        }

        async fn merge_pr(&self, _pr_number: u64, _method: MergeMethod) -> anyhow::Result<()> {
            Ok(())
        }
    }

    fn sample_plan() -> AdaptPlan {
        AdaptPlan {
            milestones: vec![PlannedMilestone {
                title: "M0: Foundation".into(),
                description: "Setup".into(),
                issues: vec![
                    PlannedIssue {
                        title: "feat: setup".into(),
                        body: "Setup the project".into(),
                        labels: vec!["enhancement".into()],
                        blocked_by_titles: vec![],
                    },
                    PlannedIssue {
                        title: "test: add tests".into(),
                        body: "Add tests".into(),
                        labels: vec!["testing".into()],
                        blocked_by_titles: vec!["feat: setup".into()],
                    },
                ],
            }],
            maestro_toml_patch: None,
            workflow_guide: None,
        }
    }

    fn sample_report() -> AdaptReport {
        AdaptReport {
            summary: "test".into(),
            modules: vec![],
            tech_debt_items: vec![],
        }
    }

    fn sample_report_with_debt() -> AdaptReport {
        AdaptReport {
            summary: "test".into(),
            modules: vec![],
            tech_debt_items: vec![
                TechDebtItem {
                    title: "Missing tests".into(),
                    description: "No tests for auth".into(),
                    location: "src/auth.rs".into(),
                    suggested_fix: "Add unit tests".into(),
                    category: TechDebtCategory::MissingTests,
                    severity: TechDebtSeverity::High,
                },
                TechDebtItem {
                    title: "Dead code".into(),
                    description: "Unused handler".into(),
                    location: "src/legacy.rs".into(),
                    suggested_fix: "Delete module".into(),
                    category: TechDebtCategory::DeadCode,
                    severity: TechDebtSeverity::Low,
                },
                TechDebtItem {
                    title: "Hardcoded secret".into(),
                    description: "API key in source".into(),
                    location: "src/config.rs:42".into(),
                    suggested_fix: "Use env var".into(),
                    category: TechDebtCategory::SecurityConcern,
                    severity: TechDebtSeverity::Critical,
                },
            ],
        }
    }

    #[tokio::test]
    async fn adapt_cancel_between_items() {
        let client = FakeProvider::new();
        let cancel = CancellationToken::new();
        client.state.lock().unwrap().cancel_on_create_issue = Some(cancel.clone());
        let mut plan = sample_plan();
        plan.milestones.push(PlannedMilestone {
            title: "M1: Next".into(),
            description: "Later".into(),
            issues: vec![],
        });
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client).with_cancel(cancel);

        let result = materializer
            .materialize(&plan, &sample_report_with_debt(), false)
            .await
            .unwrap();

        // The issue in flight when cancel fired finishes; nothing after it.
        assert_eq!(
            client.create_issue_calls().len(),
            1,
            "no issue after cancel"
        );
        assert_eq!(
            client.create_milestone_calls().len(),
            1,
            "no milestone after cancel"
        );
        assert_eq!(
            result.issues_created.len(),
            1,
            "the result lists what was written"
        );
        assert!(
            result.tech_debt_issue.is_none(),
            "no tech-debt issue after cancel"
        );
    }

    #[tokio::test]
    async fn adapt_failed_create_keeps_what_was_written() {
        let client = FakeProvider::new();
        client.state.lock().unwrap().fail_create_issue_at = Some(2);
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);

        let err = materializer
            .materialize(&sample_plan(), &sample_report(), false)
            .await
            .unwrap_err();

        let partial = err
            .downcast_ref::<PartialMaterialize>()
            .expect("a failed create carries what was written");
        assert_eq!(partial.written.milestones_created.len(), 1);
        let titles: Vec<_> = partial
            .written
            .issues_created
            .iter()
            .map(|i| &i.title)
            .collect();
        assert_eq!(titles, ["feat: setup"], "the first issue was written");
        let text = err.to_string();
        assert!(
            text.contains("HTTP 502"),
            "the cause stays in the message: {text}"
        );
        assert!(text.contains("1 milestones, 1 issues"), "{text}");
    }

    #[tokio::test]
    async fn materialize_creates_milestones_before_issues() {
        let client = FakeProvider::new();
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.milestones_created.len(), 1);
        assert_eq!(result.issues_created.len(), 2);

        // Milestone was created with number 1
        assert_eq!(result.milestones_created[0].number, 1);
        // Issues were assigned to milestone 1
        assert_eq!(result.issues_created[0].milestone_number, Some(1));
        assert_eq!(result.issues_created[1].milestone_number, Some(1));
    }

    #[tokio::test]
    async fn materialize_resolves_blocked_by_titles() {
        let client = FakeProvider::new();
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        let calls = client.create_issue_calls();
        assert_eq!(calls.len(), 2);
        // Second issue should have blocked_by reference to first issue (#1)
        assert!(
            calls[1].body.contains("#1"),
            "Second issue body should contain reference to first issue: {}",
            calls[1].body
        );
    }

    #[tokio::test]
    async fn materialize_azure_devops_uses_provider_neutral_calls() {
        let provider = FakeProvider::new();
        provider.set_labels(vec!["enhancement".into(), "testing".into()]);
        let materializer = RepoMaterializer::new(ProviderKind::AzureDevops, &provider);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.milestones_created.len(), 1);
        assert_eq!(result.issues_created.len(), 2);
        assert_eq!(provider.create_milestone_calls().len(), 1);
        let calls = provider.create_issue_calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].labels, vec!["enhancement".to_string()]);
        assert_eq!(calls[0].milestone, Some(1));
    }

    #[tokio::test]
    async fn materialize_azure_devops_dependency_encoding_round_trips_from_body() {
        let provider = FakeProvider::new();
        provider.set_labels(vec!["enhancement".into(), "testing".into()]);
        let materializer = RepoMaterializer::new(ProviderKind::AzureDevops, &provider);
        let plan = sample_plan();
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        let calls = provider.create_issue_calls();
        let body = calls
            .iter()
            .find(|call| call.title == "test: add tests")
            .map(|call| call.body.clone())
            .expect("dependent work item should have been created");
        let issue = crate::provider::types::Issue {
            number: 2,
            title: "test: add tests".into(),
            body,
            labels: Vec::new(),
            state: "open".into(),
            html_url: String::new(),
            milestone: Some(1),
            assignees: Vec::new(),
        };

        assert_eq!(issue.blocked_by_from_body(), vec![1]);
        assert!(issue.body.contains("## Blocked By"));
        assert!(issue.body.contains("- #1 feat: setup"));
    }

    #[tokio::test]
    async fn materialize_dry_run_does_not_call_client() {
        let client = FakeProvider::new();
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, true)
            .await
            .unwrap();

        assert!(result.dry_run);
        assert!(client.create_milestone_calls().is_empty());
        assert!(client.create_issue_calls().is_empty());
    }

    #[tokio::test]
    async fn materialize_creates_tech_debt_issue_when_items_exist() {
        let client = FakeProvider::new();
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report_with_debt();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert!(result.tech_debt_issue.is_some());
        let td = result.tech_debt_issue.unwrap();
        assert_eq!(td.title, "chore: Tech debt catalog");
    }

    #[tokio::test]
    async fn materialize_skips_tech_debt_issue_when_no_items() {
        let client = FakeProvider::new();
        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert!(result.tech_debt_issue.is_none());
    }

    #[test]
    fn tech_debt_catalog_body_groups_by_severity() {
        let report = sample_report_with_debt();
        let body = build_tech_debt_catalog_body(&report.tech_debt_items);

        assert!(body.contains("### Critical"));
        assert!(body.contains("### High"));
        assert!(body.contains("### Low"));
        // Medium should be omitted (no items)
        assert!(!body.contains("### Medium"));
    }

    #[test]
    fn tech_debt_catalog_body_critical_before_low() {
        let report = sample_report_with_debt();
        let body = build_tech_debt_catalog_body(&report.tech_debt_items);

        let critical_pos = body.find("### Critical").unwrap();
        let low_pos = body.find("### Low").unwrap();
        assert!(
            critical_pos < low_pos,
            "Critical must appear before Low in the catalog"
        );
    }

    #[test]
    fn tech_debt_catalog_body_has_checkboxes() {
        let report = sample_report_with_debt();
        let body = build_tech_debt_catalog_body(&report.tech_debt_items);
        assert!(body.contains("- [ ]"));
    }

    #[test]
    fn tech_debt_catalog_body_empty_items_produces_no_sections() {
        let body = build_tech_debt_catalog_body(&[]);
        assert!(!body.contains("### Critical"));
        assert!(!body.contains("### High"));
    }

    #[test]
    fn resolve_blocked_by_appends_section() {
        let body = "Some issue body";
        let titles = vec!["feat: setup".into()];
        let mut map = HashMap::new();
        map.insert("feat: setup".to_string(), 5u64);

        let result = resolve_blocked_by(ProviderKind::Github, body, &titles, &map);
        assert!(result.contains("## Blocked By"));
        assert!(result.contains("#5"));
    }

    #[test]
    fn resolve_blocked_by_empty_titles_returns_original() {
        let body = "Some body";
        let result = resolve_blocked_by(ProviderKind::Github, body, &[], &HashMap::new());
        assert_eq!(result, "Some body");
    }

    // ── ensure_labels tests (Issue #348) ─────────────────────────────────

    fn plan_with_labels(labels: Vec<String>) -> AdaptPlan {
        AdaptPlan {
            milestones: vec![PlannedMilestone {
                title: "M0: Foundation".into(),
                description: "Setup".into(),
                issues: vec![PlannedIssue {
                    title: "feat: setup".into(),
                    body: "Setup the project".into(),
                    labels,
                    blocked_by_titles: vec![],
                }],
            }],
            maestro_toml_patch: None,
            workflow_guide: None,
        }
    }

    #[tokio::test]
    async fn ensure_labels_creates_missing_labels_with_correct_colors() {
        let client = FakeProvider::new();
        client.set_labels(vec![]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec!["enhancement".into(), "bug".into()]);
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        let calls = client.create_label_calls();
        let call_map: std::collections::HashMap<String, String> = calls.into_iter().collect();

        assert!(
            call_map.contains_key("enhancement"),
            "expected create_label call for 'enhancement'"
        );
        assert!(
            call_map.contains_key("bug"),
            "expected create_label call for 'bug'"
        );
        assert_eq!(call_map["enhancement"], "A2EEEF");
        assert_eq!(call_map["bug"], "D73A4A");
    }

    #[tokio::test]
    async fn ensure_labels_skips_labels_that_already_exist() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "bug".into()]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec!["enhancement".into(), "bug".into()]);
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert!(
            client.create_label_calls().is_empty(),
            "no create_label calls expected when labels already exist"
        );
    }

    #[tokio::test]
    async fn ensure_labels_skips_when_no_labels_needed() {
        let client = FakeProvider::new();

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec![]);
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(
            client.list_labels_call_count(),
            0,
            "list_labels must not be called when no labels are required"
        );
    }

    #[tokio::test]
    async fn ensure_labels_includes_tech_debt_labels_when_report_has_debt() {
        let client = FakeProvider::new();
        client.set_labels(vec![]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec!["type:feature".into()]);
        let report = sample_report_with_debt();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        let calls = client.create_label_calls();
        let created_names: Vec<String> = calls.iter().map(|(n, _)| n.clone()).collect();

        assert!(
            created_names.contains(&"tech-debt".to_string()),
            "expected 'tech-debt' to be created; got: {:?}",
            created_names
        );
        assert!(
            created_names.contains(&"enhancement".to_string()),
            "expected 'enhancement' to be created; got: {:?}",
            created_names
        );
    }

    #[tokio::test]
    async fn materialize_succeeds_on_fresh_repo_with_empty_labels() {
        let client = FakeProvider::new();
        client.set_labels(vec![]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.issues_created.len(), 2, "all issues must be created");
        assert!(
            !client.create_label_calls().is_empty(),
            "labels should have been created on a fresh repo"
        );
    }

    #[tokio::test]
    async fn materialize_is_idempotent_when_labels_already_exist() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.issues_created.len(), 2);
        assert!(
            client.create_label_calls().is_empty(),
            "no labels should be created when all already exist"
        );
    }

    #[test]
    fn color_for_label_returns_standard_color_for_known_labels() {
        for (label, expected_color) in STANDARD_LABEL_COLORS {
            let got = color_for_label(label);
            assert_eq!(
                got, *expected_color,
                "label '{}': expected '{}' got '{}'",
                label, expected_color, got
            );
        }
    }

    #[test]
    fn color_for_label_returns_default_color_for_unknown_label() {
        let got = color_for_label("some-custom-unknown-label");
        assert_eq!(got, DEFAULT_LABEL_COLOR);
    }

    #[tokio::test]
    async fn materialize_dry_run_skips_ensure_labels() {
        let client = FakeProvider::new();
        client.set_labels(vec![]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, true)
            .await
            .unwrap();

        assert!(result.dry_run);
        assert_eq!(client.list_labels_call_count(), 0);
        assert!(client.create_label_calls().is_empty());
    }

    #[tokio::test]
    async fn ensure_labels_propagates_list_labels_error() {
        let client = FakeProvider::new();
        client.set_list_labels_error("gh: HTTP 403 Forbidden");

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec!["enhancement".into()]);
        let report = sample_report();

        let result = materializer.materialize(&plan, &report, false).await;

        assert!(
            result.is_err(),
            "materialize must return Err when list_labels fails"
        );
        assert!(
            client.create_issue_calls().is_empty(),
            "no issues should be created when ensure_labels fails"
        );
    }

    #[tokio::test]
    async fn ensure_labels_propagates_create_label_error() {
        let client = FakeProvider::new();
        client.set_labels(vec![]);
        client.set_create_label_error("gh: HTTP 422 Unprocessable Entity");

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = plan_with_labels(vec!["enhancement".into()]);
        let report = sample_report();

        let result = materializer.materialize(&plan, &report, false).await;

        assert!(
            result.is_err(),
            "materialize must return Err when create_label fails"
        );
        assert!(
            client.create_issue_calls().is_empty(),
            "no issues should be created when ensure_labels fails"
        );
    }

    // ── Issue #454: reused/skipped outcomes ────────────────────────────

    fn make_milestone(number: u64, title: &str, state: &str) -> crate::provider::types::Milestone {
        crate::provider::types::Milestone {
            number,
            title: title.to_string(),
            description: String::new(),
            state: state.to_string(),
            open_issues: 0,
            closed_issues: 0,
            due_on: None,
            created_at: None,
        }
    }

    fn make_seeded_issue(number: u64, title: &str, state: &str) -> crate::provider::types::Issue {
        crate::provider::types::Issue {
            number,
            title: title.to_string(),
            body: String::new(),
            labels: Vec::new(),
            state: state.to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{}", number),
            milestone: None,
            assignees: Vec::new(),
        }
    }

    #[tokio::test]
    async fn materialize_reuses_existing_milestone_instead_of_creating_duplicate() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);
        client.set_existing_milestones(vec![make_milestone(42, "M0: Foundation", "open")]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.milestones_created.len(), 1);
        assert!(
            result.milestones_created[0].reused,
            "reused flag must be true for pre-existing milestone"
        );
        assert_eq!(result.milestones_created[0].number, 42);
        assert!(
            client.create_milestone_calls().is_empty(),
            "no POST should have occurred for the existing milestone"
        );
        // Child issues are still created against the reused milestone number.
        assert_eq!(result.issues_created.len(), 2);
        for issue in &result.issues_created {
            assert_eq!(issue.milestone_number, Some(42));
        }
    }

    #[tokio::test]
    async fn materialize_skips_duplicate_issue_and_continues_batch() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);
        // Seed one of the three planned issues (sample_plan has 2; simulate
        // first one already existing).
        client.set_existing_issues(vec![make_seeded_issue(101, "feat: setup", "open")]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.issues_skipped.len(), 1);
        assert_eq!(result.issues_skipped[0].number, 101);
        assert_eq!(result.issues_skipped[0].reason, SkipReason::DuplicateTitle);
        // The other one still created.
        assert_eq!(result.issues_created.len(), 1);
        assert_eq!(result.issues_created[0].title, "test: add tests");
    }

    #[tokio::test]
    async fn materialize_resolves_blocked_by_for_skipped_issues() {
        // The test: a later issue's blocked_by references a skipped (pre-existing)
        // earlier issue; the resolved body must contain the existing issue number.
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);
        client.set_existing_issues(vec![make_seeded_issue(500, "feat: setup", "open")]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        // The mock records create_issue_calls for non-dupes only. The second
        // issue ("test: add tests") is the one that references the skipped one.
        let calls = client.create_issue_calls();
        let Some(test_call) = calls.iter().find(|c| c.title == "test: add tests") else {
            panic!(
                "test issue should have been created, got calls: {:?}",
                calls
            );
        };
        assert!(
            test_call.body.contains("#500"),
            "body must reference existing issue number 500, got: {}",
            test_call.body
        );
    }

    #[tokio::test]
    async fn materialize_is_fully_idempotent_on_second_run() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let first = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();
        let second = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(
            first
                .milestones_created
                .iter()
                .filter(|m| !m.reused)
                .count(),
            1
        );
        assert_eq!(
            second
                .milestones_created
                .iter()
                .filter(|m| !m.reused)
                .count(),
            0,
            "second run must reuse milestone"
        );
        assert_eq!(second.issues_created.len(), 0);
        assert_eq!(second.issues_skipped.len(), first.issues_created.len());
    }

    #[tokio::test]
    async fn materialize_records_reused_milestone_title() {
        let client = FakeProvider::new();
        client.set_labels(vec!["enhancement".into(), "testing".into()]);
        client.set_existing_milestones(vec![make_milestone(7, "M0: Foundation", "closed")]);

        let materializer = RepoMaterializer::new(ProviderKind::Github, &client);
        let plan = sample_plan();
        let report = sample_report();

        let result = materializer
            .materialize(&plan, &report, false)
            .await
            .unwrap();

        assert_eq!(result.milestones_created[0].number, 7);
        assert!(result.milestones_created[0].reused);
    }
}
