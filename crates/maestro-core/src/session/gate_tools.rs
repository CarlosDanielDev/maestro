//! #1845: allowed tools a headless session gets from its own config.
//!
//! A headless Claude run has nobody to approve a tool. Under `acceptEdits`
//! it can edit files, but every `cargo`/`git`/test call is refused, so the
//! agent writes code it never builds. The fix is narrow: the commands the
//! project already declares for verification (`[sessions.completion_gates]`,
//! `[gates] test_command` and `[project]` build/test) become exact-match `Bash(<cmd>)` rules, plus
//! a small set of exact git commands. Nothing else: no `Bash(*)`, no
//! wildcard rule at all, no bypass.
//!
//! Rule syntax: <https://code.claude.com/docs/en/permissions>. A rule with
//! no `*` matches one exact command. Shell operators (`&&`, `;`, `|`) split
//! a command, and every part must be allowed on its own. A trailing `*`
//! would let the agent add any option (`git diff --output=<path>` writes a
//! file anywhere, `--ext-diff` runs a program), so no rule has one.

use crate::config::Config;
use crate::config::trust::TrustDecision;

/// Exact git commands a session may run in its own worktree: read its
/// state and stage its work. No commit: maestro commits and pushes the
/// worktree itself on completion (`GitOps::commit_and_push`), and a commit
/// rule cannot be written so that its message cannot carry options.
pub const GIT_RULES: [&str; 7] = [
    "Bash(git status)",
    "Bash(git status --short)",
    "Bash(git diff)",
    "Bash(git diff --stat)",
    "Bash(git diff --cached)",
    "Bash(git log --oneline -n 20)",
    "Bash(git add -A)",
];

/// Allowed-tool rules derived from `config`: one exact `Bash(<cmd>)` per
/// declared gate/build/test command, then [`GIT_RULES`]. Nothing for an
/// untrusted workspace (#1045): the commands come from the repo's config.
pub fn derived_allowed_tools(config: &Config, trust: TrustDecision) -> Vec<String> {
    if trust == TrustDecision::Untrusted {
        return Vec::new();
    }
    let gates = config.sessions.completion_gates.commands.iter();
    // `gates.test_command` is the default gate maestro runs (#1845 judge).
    let default_gate = config
        .gates
        .enabled
        .then_some(config.gates.test_command.as_str());
    let declared = gates.map(|g| g.run.as_str()).chain(default_gate).chain(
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
/// could split the list. Shell characters (`;`, `&&`, `|`, `$( )`) are
/// kept: the command is trust-gated and maestro already runs it through a
/// shell as a gate, so the rule gives the agent no new power.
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
