//! Stringification helpers for the milestone health report (#500).

use crate::milestone_health::types::{DorResult, GraphAnomaly, MissingField};

pub fn missing_fields(missing: &[MissingField]) -> String {
    use MissingField::*;
    missing
        .iter()
        .map(|m| match m {
            Section(s) => (*s).to_string(),
            WeakAcceptanceCriteria => "weak Acceptance Criteria".into(),
            WeakBlockedBy => "weak Blocked By".into(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn anomaly(a: &GraphAnomaly) -> String {
    use GraphAnomaly::*;
    match a {
        MissingDependencyGraphSection => "missing `## Dependency Graph` section".into(),
        MissingSequenceLine => "missing `Sequence:` line".into(),
        CircularDependency { cycle } => format!(
            "circular dependency: {}",
            cycle
                .iter()
                .map(|n| format!("#{}", n))
                .collect::<Vec<_>>()
                .join(" → ")
        ),
        CrossMilestoneBlockedBy { issue, blocker } => {
            format!("#{issue} is blocked by #{blocker} (outside milestone)")
        }
        WrongLevelAssignment {
            issue,
            expected,
            found,
        } => format!("#{issue} at Level {found} but should be at Level {expected}"),
        IssueMissingFromGraph { issue } => format!("#{issue} missing from graph"),
        GraphReferencesUnknownIssue { issue } => format!("graph references unknown issue #{issue}"),
    }
}

/// Finding severity in Milestone review (#1283), worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Blocker,
    Warning,
    Notice,
}

impl Severity {
    pub const ALL: [Severity; 3] = [Severity::Blocker, Severity::Warning, Severity::Notice];

    pub fn glyph(self) -> &'static str {
        match self {
            Severity::Blocker => "✗",
            Severity::Warning => "!",
            Severity::Notice => "○",
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Severity::Blocker => "✗ BLOCKERS",
            Severity::Warning => "! WARNINGS",
            Severity::Notice => "○ NOTICES",
        }
    }
}

/// One finding row: severity, text and the fix tag.
pub fn anomaly_finding(a: &GraphAnomaly) -> (Severity, String, &'static str) {
    use GraphAnomaly::*;
    let (severity, fix) = match a {
        CircularDependency { .. } => (Severity::Blocker, "◐ patch lists"),
        MissingDependencyGraphSection => (Severity::Blocker, "✓ patch fixes"),
        WrongLevelAssignment { .. } | IssueMissingFromGraph { .. } => {
            (Severity::Warning, "✓ patch fixes")
        }
        CrossMilestoneBlockedBy { .. } => (Severity::Warning, "· manual"),
        MissingSequenceLine | GraphReferencesUnknownIssue { .. } => {
            (Severity::Notice, "✓ patch fixes")
        }
    };
    (severity, anomaly(a), fix)
}

/// A failed DoR result as a finding; `None` when it passed.
pub fn dor_finding(r: &DorResult) -> Option<(Severity, String, &'static str)> {
    if r.passed() {
        return None;
    }
    let severity = if r
        .missing
        .iter()
        .any(|m| matches!(m, MissingField::Section(_)))
    {
        Severity::Warning
    } else {
        Severity::Notice
    };
    let text = format!(
        "#{} DoR missing: {}",
        r.issue_number,
        missing_fields(&r.missing)
    );
    Some((severity, text, "✎ edit issue"))
}
