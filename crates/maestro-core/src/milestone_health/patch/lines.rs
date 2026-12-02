//! Text helpers for the patch generator.

use std::collections::BTreeMap;

/// The first `• ... #N ...` line of the original description, as written.
pub(super) fn original_issue_line(description: &str, number: u64) -> Option<String> {
    let tag = format!("#{number}");
    description.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix('•')?.trim_start();
        let rest = rest.strip_prefix('✅').map_or(rest, str::trim_start);
        let after = rest.strip_prefix(tag.as_str())?;
        (!after.starts_with(|c: char| c.is_ascii_digit())).then(|| line.trim_end().to_string())
    })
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
