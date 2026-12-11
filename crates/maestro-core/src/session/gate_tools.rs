//! #1845: allowed tools a headless session gets from its own config.
//!
//! A headless Claude run has nobody to approve a tool. Under `acceptEdits`
//! it can edit files, but every `cargo`/`git`/test call is refused, so the
//! agent writes code it never builds. The fix is narrow: the commands the
//! project already declares for verification (`[sessions.completion_gates]`
//! and `[project]` build/test) become exact-match `Bash(<cmd>)` rules, plus
//! a small git set. Nothing else is added — no `Bash(*)`, no bypass.
//!
//! Rule syntax: <https://code.claude.com/docs/en/permissions> — a rule with
//! no `*` matches one exact command; `Bash(git diff *)` matches `git diff`
//! with or without arguments; shell operators (`&&`, `;`, `|`) split a
//! command, and every part must be allowed on its own.

use crate::config::Config;

/// Git commands a session may run in its own worktree: read state and
/// commit its work. No push, reset, checkout or branch.
pub const GIT_RULES: [&str; 5] = [
    "Bash(git status *)",
    "Bash(git diff *)",
    "Bash(git log *)",
    "Bash(git add *)",
    "Bash(git commit *)",
];

/// Allowed-tool rules derived from `config`: one exact `Bash(<cmd>)` per
/// declared gate/build/test command, then [`GIT_RULES`].
pub fn derived_allowed_tools(config: &Config) -> Vec<String> {
    let gates = config.sessions.completion_gates.commands.iter();
    let declared = gates.map(|g| g.run.as_str()).chain(
        [&config.project.build_command, &config.project.test_command]
            .into_iter()
            .filter_map(|c| c.as_deref()),
    );
    let rules = declared
        .filter_map(rule_for)
        .chain(GIT_RULES.map(String::from));
    merge_unique(Vec::new(), rules)
}

/// Exact-match rule for one declared command, or `None` when the command
/// could change the rule's meaning: `(` `)` and `,` could close the rule and
/// add another (`true),Bash(*`), `*` is a wildcard, control characters
/// could split the list.
fn rule_for(command: &str) -> Option<String> {
    let command = command.trim();
    let breaks_rule = |c: char| matches!(c, '(' | ')' | ',' | '*') || c.is_control();
    (!command.is_empty() && !command.contains(breaks_rule)).then(|| format!("Bash({command})"))
}

fn merge_unique(mut tools: Vec<String>, extra: impl IntoIterator<Item = String>) -> Vec<String> {
    for rule in extra {
        if !tools.contains(&rule) {
            tools.push(rule);
        }
    }
    tools
}

/// Add `derived` after a session's own `tools`. Skipped in `plan` mode
/// (read-only by intent) and when the session has no mode and no tools:
/// the #1395 guard must still refuse that run, because rules to run gates
/// alone would spawn an agent that cannot edit.
pub fn merge_derived(mode: Option<&str>, tools: Vec<String>, derived: &[String]) -> Vec<String> {
    let mode = mode.map_or("", str::trim);
    let no_mode = mode.is_empty() || mode == "default";
    if mode == "plan" || (no_mode && tools.is_empty()) {
        return tools;
    }
    merge_unique(tools, derived.iter().cloned())
}

#[cfg(test)]
#[path = "gate_tools_tests.rs"]
mod tests;
