//! Shell completions for `maestro completions <shell>` and for the files the
//! root `build.rs` ships in release tarballs and Homebrew (#1787).
//!
//! Loaded from `cli.rs` with `#[path]`, so `build.rs` picks it up too: keep it
//! free of imports from the rest of the crate.

use clap::CommandFactory;
use clap_complete::Shell;

use super::Cli;

/// The CLI as completions must see it: `Cli::command()` without hidden
/// subcommands.
///
/// `clap_complete` lists hidden subcommands, and clap has no way to remove a
/// subcommand, so the top level is rebuilt with the same name, text, flags and
/// settings. Only top-level hidden subcommands are dropped; none are nested
/// today. `completion_command_keeps_help_and_version` fails if a setting is lost.
pub fn completion_command() -> clap::Command {
    let full = Cli::command();
    // The `name` and `version` setters need `'static` strings, so take them
    // from the same sources the derive uses.
    let mut cmd = clap::Command::new("maestro")
        .version(env!("CARGO_PKG_VERSION"))
        .args(full.get_arguments().cloned())
        .groups(full.get_groups().cloned())
        .subcommands(full.get_subcommands().filter(|s| !s.is_hide_set()).cloned())
        .subcommand_required(full.is_subcommand_required_set())
        .arg_required_else_help(full.is_arg_required_else_help_set())
        .propagate_version(full.is_propagate_version_set())
        .disable_help_flag(full.is_disable_help_flag_set())
        .disable_version_flag(full.is_disable_version_flag_set())
        .disable_help_subcommand(full.is_disable_help_subcommand_set())
        .args_conflicts_with_subcommands(full.is_args_conflicts_with_subcommands_set());
    if let Some(text) = full.get_about() {
        cmd = cmd.about(text.clone());
    }
    if let Some(text) = full.get_long_about() {
        cmd = cmd.long_about(text.clone());
    }
    if let Some(text) = full.get_before_help() {
        cmd = cmd.before_help(text.clone());
    }
    if let Some(text) = full.get_after_help() {
        cmd = cmd.after_help(text.clone());
    }
    if let Some(text) = full.get_before_long_help() {
        cmd = cmd.before_long_help(text.clone());
    }
    if let Some(text) = full.get_after_long_help() {
        cmd = cmd.after_long_help(text.clone());
    }
    cmd
}

pub fn generate_completions<W: std::io::Write>(shell: Shell, out: &mut W) {
    clap_complete::generate(shell, &mut completion_command(), "maestro", out);
}

#[allow(dead_code)]
pub fn cmd_completions(shell: Shell) -> anyhow::Result<()> {
    generate_completions(shell, &mut std::io::stdout());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELLS: [Shell; 3] = [Shell::Bash, Shell::Zsh, Shell::Fish];

    fn script(shell: Shell) -> String {
        let mut buf = Vec::<u8>::new();
        generate_completions(shell, &mut buf);
        String::from_utf8(buf).expect("completion output must be valid UTF-8")
    }

    /// `word` appears with no name character (letter, digit, `-`, `_`) on
    /// either side, so `init` does not match inside `sync-templates-init`.
    fn has_word(text: &str, word: &str) -> bool {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        text.match_indices(word).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + word.len()..].chars().next();
            !before.is_some_and(is_name) && !after.is_some_and(is_name)
        })
    }

    fn subcommand_names(hidden: bool) -> Vec<String> {
        Cli::command()
            .get_subcommands()
            .filter(|s| s.is_hide_set() == hidden)
            .map(|s| s.get_name().to_owned())
            .collect()
    }

    #[test]
    fn completions_hide_hidden_subcommands() {
        let hidden = subcommand_names(true);
        assert!(
            !hidden.is_empty(),
            "expected at least one hidden subcommand"
        );
        for shell in SHELLS {
            let script = script(shell);
            for name in &hidden {
                assert!(
                    !has_word(&script, name),
                    "{shell:?} completions offer the hidden subcommand `{name}`"
                );
            }
        }
    }

    #[test]
    fn completions_list_every_visible_subcommand() {
        let visible = subcommand_names(false);
        assert!(visible.len() > 1, "expected visible subcommands");
        for shell in SHELLS {
            let script = script(shell);
            for name in &visible {
                assert!(
                    has_word(&script, name),
                    "{shell:?} completions miss the visible subcommand `{name}`"
                );
            }
        }
    }

    #[test]
    fn completion_command_keeps_help_and_version() {
        let mut full = Cli::command();
        let mut filtered = completion_command();
        assert_eq!(
            filtered.render_long_help().to_string(),
            full.render_long_help().to_string()
        );
        assert_eq!(filtered.render_version(), full.render_version());
        assert_eq!(
            filtered.render_usage().to_string(),
            full.render_usage().to_string()
        );
    }

    #[test]
    fn has_word_needs_name_boundaries() {
        assert!(has_word("opts=\"run mangen help\"", "mangen"));
        assert!(!has_word("opts=\"run mangen-x help\"", "mangen"));
        assert!(!has_word("xmangen", "mangen"));
    }
}
