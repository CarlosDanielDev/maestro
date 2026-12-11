//! Anti-rot guard for the README (#1825).
//!
//! Past rewrites left an expired deadline banner, dead keybindings and
//! removed features on the front page for months. These tests fail when
//! the README drifts from the binary again:
//!
//! - no hardcoded deadline banner (`before **20…`); dated facts belong in
//!   a dated guide, not the front page;
//! - every `maestro <command>` shown inside a fenced code block exists in
//!   the clap definition (`maestro_cli::cli::Cli`, derived at test time,
//!   never a hardcoded copy);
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

/// A bare command word: starts with a lowercase ASCII letter, then only
/// letters, digits or `-`. Rejects flags (`--check`), placeholders
/// (`<shell>`), and shell syntax (`&&`, quoted strings).
fn is_plain_word(token: &str) -> bool {
    let mut chars = token.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Every `maestro <command>` named in fenced code blocks. Subcommands one
/// level down (`maestro team launch`) are validated too: when a named
/// command has children, the next word on the line is checked against
/// them, so `maestro completions bash` is not mistaken for a subcommand.
fn commands_shown_in_readme() -> Vec<String> {
    let mut shown = Vec::new();
    for line in fenced_lines() {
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
    assert!(
        README.contains("plans/session-followups/STUDY.md"),
        "the Measured table must cite plans/session-followups/STUDY.md"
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
