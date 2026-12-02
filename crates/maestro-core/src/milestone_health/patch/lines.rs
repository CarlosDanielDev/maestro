//! Text helpers for the patch generator.

use std::collections::BTreeMap;

use crate::milestone_health::graph::parse_issue_bullet;

/// The first bullet for `#N` inside the graph section, as written. It reads
/// the same bullets `parse_graph` does (`•` and `-`), and nothing above the
/// graph heading or after the next `## ` heading.
pub(super) fn original_issue_line(description: &str, number: u64) -> Option<String> {
    description
        .lines()
        .skip_while(|l| !l.trim_end().starts_with("## Dependency Graph"))
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .find(|l| parse_issue_bullet(l.trim_end()).is_some_and(|(n, _)| n == number))
        .map(|l| l.trim_end().to_string())
}

pub(super) fn sequence_line(by_level: &BTreeMap<usize, Vec<u64>>) -> String {
    if by_level.is_empty() {
        return String::from("Sequence: (empty)");
    }
    let parts: Vec<String> = by_level
        .values()
        .map(|members| {
            members
                .iter()
                .map(|n| format!("#{}", n))
                .collect::<Vec<_>>()
                .join(" ∥ ")
        })
        .collect();
    format!("Sequence: {}", parts.join(" → "))
}

pub(super) fn preamble_text(description: &str) -> String {
    let mut out = String::new();
    for line in description.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed.starts_with("## Dependency Graph") {
            break;
        }
        out.push_str(line);
    }
    out
}
