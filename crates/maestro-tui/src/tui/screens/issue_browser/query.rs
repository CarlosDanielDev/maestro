//! The `/` query of the issues browser (#1268): words, `label:`, `ms:` and
//! `#n`. A token that does not parse is a plain word, so it filters by title.

use crate::provider::types::Issue;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct IssueQuery {
    /// Lower-case words; each must appear in the title.
    pub words: Vec<String>,
    /// Lower-case label names; each must match a label exactly.
    pub labels: Vec<String>,
    pub milestone: Option<u64>,
    pub number: Option<u64>,
}

impl IssueQuery {
    pub(crate) fn parse(text: &str) -> Self {
        let mut query = Self::default();
        for token in text.split_whitespace() {
            let lower = token.to_lowercase();
            if let Some(label) = lower.strip_prefix("label:") {
                if !label.is_empty() {
                    query.labels.push(label.to_string());
                }
            } else if let Some(ms) = lower.strip_prefix("ms:").and_then(|v| v.parse().ok()) {
                query.milestone = Some(ms);
            } else if let Some(n) = lower.strip_prefix('#').and_then(|v| v.parse().ok()) {
                query.number = Some(n);
            } else {
                query.words.push(lower);
            }
        }
        query
    }

    pub(crate) fn matches(&self, issue: &Issue) -> bool {
        let title = issue.title.to_lowercase();
        self.number.is_none_or(|n| issue.number == n)
            && self.milestone.is_none_or(|ms| issue.milestone == Some(ms))
            && self
                .labels
                .iter()
                .all(|want| issue.labels.iter().any(|l| l.to_lowercase() == *want))
            && self.words.iter().all(|w| title.contains(w.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::IssueQuery;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn issue_query_parse() {
        let cases: Vec<(&str, IssueQuery)> = vec![
            ("", IssueQuery::default()),
            (
                "Login  Flow",
                IssueQuery {
                    words: words(&["login", "flow"]),
                    ..Default::default()
                },
            ),
            (
                "label:Bug",
                IssueQuery {
                    labels: words(&["bug"]),
                    ..Default::default()
                },
            ),
            (
                "label:maestro:in-progress",
                IssueQuery {
                    labels: words(&["maestro:in-progress"]),
                    ..Default::default()
                },
            ),
            (
                "ms:32",
                IssueQuery {
                    milestone: Some(32),
                    ..Default::default()
                },
            ),
            (
                "ms:v0.32",
                IssueQuery {
                    words: words(&["ms:v0.32"]),
                    ..Default::default()
                },
            ),
            (
                "#1268",
                IssueQuery {
                    number: Some(1268),
                    ..Default::default()
                },
            ),
            (
                "#abc",
                IssueQuery {
                    words: words(&["#abc"]),
                    ..Default::default()
                },
            ),
            ("label:", IssueQuery::default()),
            (
                "fix label:bug ms:3 #7",
                IssueQuery {
                    words: words(&["fix"]),
                    labels: words(&["bug"]),
                    milestone: Some(3),
                    number: Some(7),
                },
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(IssueQuery::parse(input), expected, "input: {input:?}");
        }
    }
}
