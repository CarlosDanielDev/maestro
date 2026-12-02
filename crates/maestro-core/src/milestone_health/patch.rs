//! Patch generator: render a corrected milestone description (#500).
//!
//! The output is byte-deterministic for a given (milestone, issues, anomalies)
//! triple — required so insta snapshots are stable. We never let `HashMap`
//! iteration order leak into the output: every rendered list is sorted by
//! issue number ascending.

use std::collections::{BTreeMap, HashSet};

use crate::milestone_health::graph::{compute_levels, parse_graph};
use crate::milestone_health::types::GraphAnomaly;
use crate::provider::types::{Issue, Milestone};

mod lines;
use lines::{original_issue_line, preamble_text, sequence_line};

const GRAPH_HEADING: &str = "## Dependency Graph (Implementation Order)";

/// Generate a corrected milestone description.
///
/// Rules:
/// - Preserves any text that appears before the original `## Dependency
///   Graph` heading (the milestone "summary line" + paragraphs).
/// - Re-emits the dependency graph using `compute_levels()` ordering.
/// - Preserves `✅` markers from the original graph for any issue number
///   that bore one.
/// - Emits issue lines as `• #NNN <title>` if a title is known, else `• #NNN`.
/// - Annotates cycle members with a `(cycle)` warning suffix — they cannot
///   be placed at a deterministic level until the cycle is broken.
pub fn generate_patch(
    milestone: &Milestone,
    issues: &[Issue],
    anomalies: &[GraphAnomaly],
) -> String {
    generate_patch_with(milestone, issues, anomalies, &[])
}

/// [`generate_patch`] with per-change selection (#1283).
///
/// `accepted[i]` pairs with `anomalies[i]`; an index past the end counts as
/// accepted. A skipped anomaly keeps its original placement.
pub fn generate_patch_with(
    milestone: &Milestone,
    issues: &[Issue],
    anomalies: &[GraphAnomaly],
    accepted: &[bool],
) -> String {
    let preamble = preamble_text(&milestone.description);

    let titles: BTreeMap<u64, String> =
        issues.iter().map(|i| (i.number, i.title.clone())).collect();
    let original = parse_graph(&milestone.description);
    let preserved_completed: HashSet<u64> = original.completed_issues().into_iter().collect();

    let milestone_set: HashSet<u64> = issues.iter().map(|i| i.number).collect();
    // issue → Some(level), or None for an unbroken cycle member.
    let mut placement: BTreeMap<u64, Option<usize>> =
        compute_levels(issues, &milestone_set).into_iter().collect();

    let skipped = |i: usize| !accepted.get(i).copied().unwrap_or(true);
    let original_levels = original.issue_to_level();
    let mut cycle_note = false;
    let mut verbatim: BTreeMap<u64, String> = BTreeMap::new();
    for (i, anomaly) in anomalies.iter().enumerate() {
        match anomaly {
            GraphAnomaly::CircularDependency { .. } if !skipped(i) => cycle_note = true,
            GraphAnomaly::CircularDependency { cycle } => {
                for n in cycle {
                    if let Some(l) = original_levels.get(n) {
                        placement.insert(*n, Some(*l));
                    }
                }
            }
            GraphAnomaly::WrongLevelAssignment { issue, found, .. } if skipped(i) => {
                placement.insert(*issue, Some(*found));
            }
            GraphAnomaly::IssueMissingFromGraph { issue } if skipped(i) => {
                placement.remove(issue);
            }
            GraphAnomaly::GraphReferencesUnknownIssue { issue } if skipped(i) => {
                if let Some(l) = original_levels.get(issue) {
                    placement.insert(*issue, Some(*l));
                    // Its title is not in `issues`: keep the line as written.
                    if let Some(line) = original_issue_line(&milestone.description, *issue) {
                        verbatim.insert(*issue, line);
                    }
                }
            }
            _ => {}
        }
    }

    let mut by_level: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
    let mut cycle_members_sorted: Vec<u64> = Vec::new();
    for (issue_num, lvl) in &placement {
        match lvl {
            Some(n) => by_level.entry(*n).or_default().push(*issue_num),
            None => cycle_members_sorted.push(*issue_num),
        }
    }

    let mut out = String::new();
    if !preamble.is_empty() {
        out.push_str(preamble.trim_end());
        out.push_str("\n\n");
    }

    out.push_str(GRAPH_HEADING);
    out.push_str("\n\n");

    if by_level.is_empty() && cycle_members_sorted.is_empty() {
        out.push_str("(no issues)\n");
    } else {
        for (lvl, members) in &by_level {
            let depends = if *lvl == 0 {
                "no dependencies".to_string()
            } else {
                format!("depends on Level {}", lvl - 1)
            };
            out.push_str(&format!("Level {} — {}:\n", lvl, depends));
            for n in members {
                emit_issue_line(
                    &mut out,
                    *n,
                    &titles,
                    preserved_completed.contains(n),
                    &verbatim,
                );
            }
            out.push('\n');
        }

        if !cycle_members_sorted.is_empty() {
            out.push_str("Cycle members (resolve before assigning levels):\n");
            for n in &cycle_members_sorted {
                emit_issue_line(
                    &mut out,
                    *n,
                    &titles,
                    preserved_completed.contains(n),
                    &verbatim,
                );
            }
            out.push('\n');
        }

        out.push_str(&sequence_line(&by_level));
        out.push('\n');
    }

    if cycle_note {
        out.push_str(
            "\n> Note: cycles were detected and listed above; resolve them before merging.\n",
        );
    }

    out
}

/// Whether the user may skip this anomaly's fix in the Changes step (#1283).
/// The graph layout (heading, `Sequence:` line) is always rewritten, and a
/// cross-milestone blocker is not something the description can fix.
pub fn is_selectable(anomaly: &GraphAnomaly) -> bool {
    matches!(
        anomaly,
        GraphAnomaly::CircularDependency { .. }
            | GraphAnomaly::WrongLevelAssignment { .. }
            | GraphAnomaly::IssueMissingFromGraph { .. }
            | GraphAnomaly::GraphReferencesUnknownIssue { .. }
    )
}

fn emit_issue_line(
    out: &mut String,
    number: u64,
    titles: &BTreeMap<u64, String>,
    completed: bool,
    verbatim: &BTreeMap<u64, String>,
) {
    if let Some(line) = verbatim.get(&number) {
        out.push_str(line);
        out.push('\n');
        return;
    }
    let title = titles
        .get(&number)
        .map(|s| s.as_str())
        .unwrap_or("placeholder");
    let prefix = if completed { "• ✅ " } else { "• " };
    out.push_str(&format!("{}#{} {}\n", prefix, number, title));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::types::{Issue, Milestone};

    fn ms(description: &str) -> Milestone {
        Milestone {
            number: 1,
            title: "v1.0".to_string(),
            description: description.to_string(),
            state: "open".to_string(),
            open_issues: 0,
            closed_issues: 0,
            due_on: None,
            created_at: None,
        }
    }

    fn issue(number: u64, title: &str, blockers: &[u64]) -> Issue {
        let mut body = format!("## Overview\n\n{}\n\n## Blocked By\n\n", title);
        if blockers.is_empty() {
            body.push_str("- None\n");
        } else {
            for b in blockers {
                body.push_str(&format!("- #{} placeholder\n", b));
            }
        }
        Issue {
            number,
            title: title.to_string(),
            body,
            labels: vec!["type:feature".to_string()],
            state: "open".to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{}", number),
            milestone: Some(1),
            assignees: vec![],
        }
    }

    // C-1
    #[test]
    fn patch_wrong_level_fix() {
        let m = ms(
            "Header summary.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n• #2 b\n• #3 c\n\nSequence: #1 ∥ #2 ∥ #3\n",
        );
        let issues = vec![issue(1, "a", &[]), issue(2, "b", &[]), issue(3, "c", &[2])];
        let anomalies = vec![GraphAnomaly::WrongLevelAssignment {
            issue: 3,
            expected: 1,
            found: 0,
        }];
        let out = generate_patch(&m, &issues, &anomalies);
        insta::assert_snapshot!("milestone_health__patch_wrong_level_fix", out);
    }

    // C-2
    #[test]
    fn patch_cycle_break_note() {
        let m = ms(
            "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #4 a\n• #5 b\n",
        );
        let issues = vec![issue(4, "a", &[5]), issue(5, "b", &[4])];
        let anomalies = vec![GraphAnomaly::CircularDependency { cycle: vec![4, 5] }];
        let out = generate_patch(&m, &issues, &anomalies);
        insta::assert_snapshot!("milestone_health__patch_cycle_break", out);
    }

    // C-3
    #[test]
    fn patch_add_missing_issue() {
        let m = ms("Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n");
        let issues = vec![issue(1, "a", &[]), issue(7, "g", &[])];
        let anomalies = vec![GraphAnomaly::IssueMissingFromGraph { issue: 7 }];
        let out = generate_patch(&m, &issues, &anomalies);
        insta::assert_snapshot!("milestone_health__patch_add_missing_issue", out);
    }

    // C-4
    #[test]
    fn patch_preserves_completed_markers() {
        let m = ms(
            "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• ✅ #1 done\n\nLevel 1:\n• #2 wip\n",
        );
        let issues = vec![issue(1, "done", &[]), issue(2, "wip", &[1])];
        let out = generate_patch(&m, &issues, &[]);
        insta::assert_snapshot!("milestone_health__patch_preserves_completed", out);
    }

    // C-5
    #[test]
    fn patch_sequence_line_sequential() {
        let m = ms("Header.");
        let issues = vec![issue(1, "a", &[]), issue(2, "b", &[1]), issue(3, "c", &[2])];
        let out = generate_patch(&m, &issues, &[]);
        insta::assert_snapshot!("milestone_health__patch_sequence_sequential", out);
    }

    // C-6
    #[test]
    fn patch_sequence_line_parallel() {
        let m = ms("Header.");
        let issues = vec![
            issue(1, "a", &[]),
            issue(2, "b", &[1]),
            issue(3, "c", &[1]),
            issue(4, "d", &[2, 3]),
        ];
        let out = generate_patch(&m, &issues, &[]);
        insta::assert_snapshot!("milestone_health__patch_sequence_parallel", out);
    }

    // C-7
    #[test]
    fn patch_empty_anomalies_canonical_reemit() {
        let m = ms("Header.");
        let issues = vec![issue(1, "a", &[]), issue(2, "b", &[1]), issue(3, "c", &[2])];
        let out = generate_patch(&m, &issues, &[]);
        insta::assert_snapshot!("milestone_health__patch_no_anomalies_canonical", out);
    }

    #[test]
    fn patch_with_accepted_subset() {
        let m = ms(
            "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n• #2 b\n• #3 c\n\nSequence: #1 ∥ #2 ∥ #3\n",
        );
        let issues = vec![
            issue(1, "a", &[]),
            issue(2, "b", &[]),
            issue(3, "c", &[2]),
            issue(7, "g", &[]),
        ];
        let anomalies = vec![
            GraphAnomaly::WrongLevelAssignment {
                issue: 3,
                expected: 1,
                found: 0,
            },
            GraphAnomaly::IssueMissingFromGraph { issue: 7 },
        ];
        let head = "Header.\n\n## Dependency Graph (Implementation Order)\n\n";

        // Skip the level move, keep the missing-issue fix: #3 stays on Level 0.
        let out = generate_patch_with(&m, &issues, &anomalies, &[false, true]);
        assert_eq!(
            out,
            format!(
                "{head}Level 0 — no dependencies:\n• #1 a\n• #2 b\n• #3 c\n• #7 g\n\nSequence: #1 ∥ #2 ∥ #3 ∥ #7\n"
            )
        );

        // Keep the level move, skip the missing issue: #7 stays out of the graph.
        let out = generate_patch_with(&m, &issues, &anomalies, &[true, false]);
        assert_eq!(
            out,
            format!(
                "{head}Level 0 — no dependencies:\n• #1 a\n• #2 b\n\nLevel 1 — depends on Level 0:\n• #3 c\n\nSequence: #1 ∥ #2 → #3\n"
            )
        );

        // Everything accepted is the plain patch.
        assert_eq!(
            generate_patch_with(&m, &issues, &anomalies, &[true, true]),
            generate_patch(&m, &issues, &anomalies)
        );
    }

    #[test]
    fn skipped_unknown_issue_keeps_original_line_verbatim() {
        let m = ms(
            "Header.\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n• ✅ #9 Real title, not fetched\n\nSequence: #1 ∥ #9\n",
        );
        let issues = vec![issue(1, "a", &[])];
        let anomalies = vec![GraphAnomaly::GraphReferencesUnknownIssue { issue: 9 }];
        let out = generate_patch_with(&m, &issues, &anomalies, &[false]);
        assert!(out.contains("• ✅ #9 Real title, not fetched\n"), "{out}");
        assert!(!out.contains("placeholder"), "{out}");
        // Accepted: the unknown issue leaves the graph.
        let out = generate_patch_with(&m, &issues, &anomalies, &[true]);
        assert!(!out.contains("#9"), "{out}");
    }

    #[test]
    fn skipped_unknown_issue_keeps_dash_bullet_and_ignores_text_above_the_graph() {
        let m = ms(
            "Notes:\n• #9 mentioned above the graph\n\n## Dependency Graph (Implementation Order)\n\nLevel 0:\n• #1 a\n- ✅ #9 Real title\n\nSequence: #1 ∥ #9\n",
        );
        let issues = vec![issue(1, "a", &[])];
        let anomalies = vec![GraphAnomaly::GraphReferencesUnknownIssue { issue: 9 }];
        let out = generate_patch_with(&m, &issues, &anomalies, &[false]);
        assert!(out.contains("\n- ✅ #9 Real title\n"), "{out}");
        assert!(!out.contains("placeholder"), "{out}");
    }

    // C-8
    #[test]
    fn patch_output_is_deterministic_across_calls() {
        let m = ms("Header.");
        let issues = vec![
            issue(11, "a", &[]),
            issue(22, "b", &[]),
            issue(33, "c", &[]),
        ];
        let out1 = generate_patch(&m, &issues, &[]);
        let out2 = generate_patch(&m, &issues, &[]);
        assert_eq!(out1, out2);
    }
}
