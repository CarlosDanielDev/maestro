//! `maestro sync-templates` subcommand.
//!
//! Renders every canonical command under `.maestro/templates/commands/` for
//! every registered provider, writes outputs to the provider's `target_dir()`
//! (for repo-discovered providers like Claude) or to a per-provider cache
//! directory (for HTTP-only providers like Qwen/Ollama/MiniMax), and records
//! SHA-256 checksums of the *repo-relative* writes in `.maestro/templates.lock`
//! for CI drift detection.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]

pub mod banner;
pub mod diff;
pub mod golden_rules;
pub mod lockfile;
pub mod registry;
pub mod runner;
#[cfg(test)]
mod runner_tests;

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use maestro_core::config::{AgentsConfig, Config};

pub use runner::{SyncOutcome, SyncRunner, SyncTemplatesError};

pub struct SyncTemplatesArgs {
    pub provider: Option<String>,
    pub check: bool,
    pub dry_run: bool,
}

/// CLI entry point. Exits the process with code 1 on drift.
pub fn cmd_sync_templates(args: SyncTemplatesArgs) -> Result<()> {
    let cwd = std::env::current_dir().context("reading current working directory")?;
    let cache_root = default_cache_root()
        .context("resolving XDG cache directory (set HOME or run from a configured environment)")?;
    // Default selection: providers enabled in [agents] (#1683).
    // All agents disabled cannot reach here: `Config::validate` rejects a
    // disabled `agents.default`.
    let agents = load_agents(&cwd)?;
    let runner = SyncRunner::new(&cwd, &cache_root).with_agents(agents);
    let outcome = runner.run(&args)?;
    print_outcome(&outcome);
    if outcome.exit_code() != 0 {
        std::process::exit(outcome.exit_code());
    }
    Ok(())
}

/// `[agents]` of the project config, found like the rest of the CLI finds it
/// (`maestro.toml`, then `.maestro/config.toml`). No config file at all means
/// an empty table — the builtin `claude` default, as `Config::resolve_agent`
/// does. A config that exists but fails to load is an error.
fn load_agents(cwd: &Path) -> Result<AgentsConfig> {
    let has_config = ["maestro.toml", ".maestro/config.toml"]
        .iter()
        .any(|name| cwd.join(name).exists());
    if !has_config {
        return Ok(AgentsConfig::default());
    }
    Config::find_and_load_in(cwd)
        .map(|c| c.agents)
        .map_err(one_line)
}

/// Config errors can span lines (TOML parse snippets). Keep the first line
/// (file and position) and the last one (the message).
fn one_line(e: anyhow::Error) -> anyhow::Error {
    let text = format!("{e:#}");
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    match (lines.first(), lines.last()) {
        (Some(first), Some(last)) if first != last => anyhow::anyhow!("{first}: {last}"),
        _ => e,
    }
}

fn default_cache_root() -> Result<PathBuf> {
    directories::ProjectDirs::from("io", "maestro", "maestro")
        .map(|p| p.cache_dir().join("rendered-templates"))
        .context("could not resolve XDG cache directory")
}

fn print_outcome(outcome: &SyncOutcome) {
    match outcome {
        SyncOutcome::InSync => println!("sync-templates: in sync"),
        SyncOutcome::Wrote(paths) => {
            println!("sync-templates: wrote {} file(s)", paths.len());
            for p in paths {
                println!("  + {}", p.display());
            }
        }
        SyncOutcome::DryRunPlanned(paths) => {
            println!("sync-templates: dry-run, {} planned write(s)", paths.len());
            for p in paths {
                println!("  ~ {}", p.display());
            }
        }
        SyncOutcome::DriftDetected { paths, diffs } => {
            eprintln!("sync-templates: DRIFT detected in {} file(s)", paths.len());
            for (p, d) in paths.iter().zip(diffs.iter()) {
                eprintln!("\n--- {}", p.display());
                eprintln!("{d}");
            }
        }
    }
}
