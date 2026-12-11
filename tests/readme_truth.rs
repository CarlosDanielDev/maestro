//! Anti-rot guard for the README (#1825).
//!
//! Past rewrites left an expired deadline banner, dead keybindings and
//! removed features on the front page for months. These tests fail when
//! the README drifts from the binary again:
//!
//! - no hardcoded deadline banner (`before **20…`); dated facts belong in
//!   a dated guide, not the front page;
//! - every `maestro <command>` shown in a fenced code block or a prose
//!   code span exists in the clap definition (`maestro_cli::cli::Cli`,
//!   derived at test time, never a hardcoded copy), and every `--flag`
//!   shown next to a command is declared by that subcommand in clap;
//! - features being removed (#1820–#1821) are not marketed as current;
//! - the required structure (pitch, measured table, shipped vs landing
//!   next, "what it is not", quickstart, TUI reality) is present.

use clap::CommandFactory;
use maestro_cli::cli::Cli;

const README: &str = include_str!("../README.md");

fn clap_command() -> clap::Command {
    let mut cmd = <Cli as CommandFactory>::command();
    cmd.build();
    cmd
}

fn is_top_level_command(name: &str) -> bool {
    clap_command().find_subcommand(name).is_some()
}

fn has_subcommands(name: &str) -> bool {
    clap_command()
        .find_subcommand(name)
        .is_some_and(|c| c.has_subcommands())
}

fn is_subcommand_of(parent: &str, name: &str) -> bool {
    clap_command()
        .find_subcommand(parent)
        .and_then(|p| p.find_subcommand(name))
        .is_some()
}

/// Content of every fenced code block: each line inside ``` fences.
fn fenced_lines() -> Vec<&'static str> {
    let mut lines = Vec::new();
    let mut in_block = false;
    for line in README.lines() {
        if line.trim_start().starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block {
            lines.push(line);
        }
    }
    lines
}

/// Inline code spans (backtick pairs) on prose lines, outside fences.
/// Prose rot hides here: a README can keep its code blocks correct while
/// a paragraph quietly shows `maestro run --nope`.
fn prose_code_spans() -> Vec<&'static str> {
    let mut spans = Vec::new();
    let mut in_block = false;
    for line in README.lines() {
        if line.trim_start().starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block {
            continue;
        }
        let mut parts = line.split('`');
        loop {
            parts.next(); // text before the opening backtick (or between pairs)
            let Some(span) = parts.next() else {
                break;
            };
            // an unbalanced trailing backtick opens no span
            if parts.next().is_none() {
                break;
            }
            spans.push(span);
        }
    }
    spans
}

/// Every code-ish line the README shows a command or flag in: fenced
/// lines plus prose code spans.
fn code_lines() -> Vec<&'static str> {
    fenced_lines()
        .into_iter()
        .chain(prose_code_spans())
        .collect()
}

/// A bare command word: starts with a lowercase ASCII letter, then only
/// letters, digits or `-`. Rejects flags (`--check`), placeholders
/// (`<shell>`), and shell syntax (`&&`, quoted strings).
fn is_plain_word(token: &str) -> bool {
    let mut chars = token.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Every `maestro <command>` named in fenced code blocks or prose code
/// spans. Subcommands one level down (`maestro team launch`) are validated
/// too: when a named command has children, the next word on the line is
/// checked against them, so `maestro completions bash` is not mistaken
/// for a subcommand.
fn commands_shown_in_readme() -> Vec<String> {
    let mut shown = Vec::new();
    for line in code_lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for (i, token) in tokens.iter().enumerate() {
            if *token != "maestro" {
                continue;
            }
            if let Some(next) = tokens.get(i + 1)
                && is_plain_word(next)
            {
                shown.push((*next).to_string());
            }
        }
        for (i, token) in tokens.iter().enumerate() {
            if *token == "maestro" || !is_top_level_command(token) || !has_subcommands(token) {
                continue;
            }
            if let Some(next) = tokens.get(i + 1)
                && is_plain_word(next)
            {
                shown.push(format!("{token} {next}"));
            }
        }
    }
    shown
}

fn command_is_real(shown: &str) -> bool {
    match shown.split_once(' ') {
        Some((parent, child)) => is_subcommand_of(parent, child),
        None => is_top_level_command(shown),
    }
}

/// Command context of a `maestro` invocation: the word(s) right after it.
/// `None` means the top-level `maestro` command. Descends one level when
/// the named command has children (`team launch`), so flags are checked
/// against the subcommand that actually receives them.
fn command_context(after: &[&str]) -> Option<String> {
    let first = after.first()?;
    if !is_plain_word(first) || !is_top_level_command(first) {
        return None;
    }
    let parent_cmd = clap_command();
    let parent = parent_cmd.find_subcommand(first)?;
    if !parent.has_subcommands() {
        return Some((*first).to_string());
    }
    if let Some(second) = after.get(1)
        && is_plain_word(second)
        && parent.find_subcommand(second).is_some()
    {
        return Some(format!("{first} {second}"));
    }
    Some((*first).to_string())
}

/// Long flags declared by a command context (`None` = the top-level
/// `maestro` command). Derived from clap at test time, never a hardcoded
/// list.
fn declared_flags(context: Option<&str>) -> Vec<String> {
    let mut root = clap_command();
    let target = match context {
        Some(ctx) => match ctx.split_once(' ') {
            Some((parent, child)) => root
                .find_subcommand_mut(parent)
                .and_then(|p| p.find_subcommand_mut(child)),
            None => root.find_subcommand_mut(ctx),
        }
        .expect("context was resolved from the same clap tree"),
        None => &mut root,
    };
    target
        .get_arguments()
        .filter_map(|a| a.get_long())
        .map(|long| format!("--{long}"))
        .collect()
}

/// Long flags (`--word`) in `text`, with surrounding punctuation
/// (`(--dry-run`, `` `--once`,``) stripped. Everything after the command
/// on the line counts, including trailing comments — conservative on
/// purpose: a flag shown in a comment still promises a flag.
fn long_flags_in(text: &str) -> Vec<String> {
    let mut flags = Vec::new();
    for raw in text.split_whitespace() {
        let token = raw.trim_matches(|c: char| c != '-' && !c.is_ascii_alphanumeric());
        let Some(name) = token.strip_prefix("--") else {
            continue;
        };
        let well_formed = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if well_formed {
            flags.push(format!("--{name}"));
        }
    }
    flags
}

/// (`command context`, `flag`) for every flag shown next to a `maestro`
/// invocation in the README; the context is `None` for the top-level
/// command (`maestro --help`). Each `maestro` token starts a segment that
/// owns its flags up to the next `maestro` token, so a line with two
/// commands (`maestro doctor && maestro trust`, or two code spans on one
/// bullet) does not charge one command with the other's flags.
fn flags_shown_in_readme() -> Vec<(Option<String>, String)> {
    let mut shown = Vec::new();
    for line in code_lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0;
        while i < tokens.len() {
            if tokens[i] != "maestro" {
                i += 1;
                continue;
            }
            let rest = &tokens[i + 1..];
            let segment_end = rest
                .iter()
                .position(|t| *t == "maestro")
                .unwrap_or(rest.len());
            let context = command_context(rest);
            let segment = rest[..segment_end].join(" ");
            for flag in long_flags_in(&segment) {
                shown.push((context.clone(), flag));
            }
            i += 1 + segment_end;
        }
    }
    shown
}

#[test]
fn no_expired_deadline_banner() {
    assert!(
        !README.contains("before **20"),
        "README carries a hardcoded deadline banner. An expiring fact \
         belongs in a dated guide (linked from the README), not on the \
         front page where it silently rots."
    );
}

#[test]
fn every_command_shown_exists_in_the_cli() {
    let shown = commands_shown_in_readme();
    assert!(
        !shown.is_empty(),
        "no `maestro <command>` found in README code blocks — did the \
         quickstart survive the rewrite?"
    );
    let unknown: Vec<&String> = shown.iter().filter(|c| !command_is_real(c)).collect();
    assert!(
        unknown.is_empty(),
        "README shows commands that do not exist in the CLI: {unknown:?}"
    );
}

#[test]
fn every_flag_shown_next_to_a_command_exists_in_the_cli() {
    let shown = flags_shown_in_readme();
    assert!(
        !shown.is_empty(),
        "no `--flag` found next to a `maestro` command in the README — \
         did the examples survive the rewrite?"
    );
    let mut unknown = Vec::new();
    for (context, flag) in &shown {
        let declared = declared_flags(context.as_deref());
        if !declared.iter().any(|f| f == flag) {
            let shown_as = match context {
                Some(ctx) => format!("maestro {ctx} {flag}"),
                None => format!("maestro {flag}"),
            };
            unknown.push(shown_as);
        }
    }
    assert!(
        unknown.is_empty(),
        "README shows flags that the named subcommand does not declare: \
         {unknown:?}"
    );
}

#[test]
fn removed_features_are_not_marketed_as_current() {
    let lowered = README.to_lowercase();
    for banned in [
        "turboquant",
        "test-slack",
        "maestro sanitize",
        "maestro insight",
    ] {
        assert!(
            !lowered.contains(banned),
            "README still mentions `{banned}`. It is being removed \
             (#1820/#1821); keep it off the front page."
        );
    }
    assert!(
        !README.contains("Matrix-style"),
        "README must not sell a Matrix-style control center (#1825): \
         maestro sells the execution engine, not a race maestro stopped \
         fighting."
    );
    assert!(
        !README.contains("auto-fork"),
        "context-overflow auto-fork is not shipped; the real checkpoint + \
         continuation work is #1550."
    );
    assert!(
        !README.contains("Nerd-font icons throughout"),
        "stale icon claim: icons fall back to ASCII when the terminal has \
         no Nerd Font."
    );
}

#[test]
fn required_structure_is_present() {
    for heading in [
        "## Measured, not promised",
        "## Shipped today",
        "## Landing next",
        "## What maestro is not",
        "## Quick start",
    ] {
        assert!(
            README.contains(heading),
            "README lost the heading `{heading}`"
        );
    }
    for phrase in ["solo-maintained", "pre-1.0", "macOS", "WSL"] {
        assert!(
            README.contains(phrase),
            "README must state plainly that maestro is {phrase}"
        );
    }
}

#[test]
fn measured_numbers_cite_their_source() {
    // Only checks that the README links the study; the test never reads
    // STUDY.md, so the full path is not written as one literal here and the
    // file stays docs-only for scripts/ci-code-changed_test.sh.
    assert!(
        README.contains("session-followups/STUDY.md"),
        "the Measured table must cite the session-followups STUDY.md"
    );
    for issue in ["issues/1525", "issues/1527", "issues/1550", "issues/1801"] {
        assert!(
            README.contains(issue),
            "Landing-next items must link their issue; missing {issue}"
        );
    }
}

#[test]
fn tui_reality_is_stated() {
    for fact in ["80x24", "⌃Q", "Esc", "`?`", "ASCII"] {
        assert!(
            README.contains(fact),
            "README must state the current TUI reality; missing `{fact}` \
             (help is `?`, quit is ⌃Q, back is Esc, minimum 80x24, ASCII \
             icon fallback)"
        );
    }
}
