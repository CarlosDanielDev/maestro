use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

// Sibling module loaded via `#[path]`-friendly direct mod declaration so
// the root `build.rs` (which includes this file directly) also picks it up.
#[path = "cli_team.rs"]
mod cli_team;
// `TeamTier` is consumed only by the runtime handler in `commands::team`;
// build.rs doesn't see that handler, so the re-export looks unused there.
#[allow(unused_imports)]
pub use cli_team::{TeamSubcommand, TeamTier};

/// Output format for sanitize reports (CLI-local, converted to sanitize::OutputFormat in `lib.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SanitizeOutputFormat {
    Text,
    Json,
    Markdown,
}

/// CLI-local PRD source (converted to adapt::prd_source::PrdSource in `lib.rs`).
///
/// Kept in this file because the root `build.rs` includes this file directly with
/// `#[path]` and must not pull in the rest of the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
#[clap(rename_all = "snake_case")]
pub enum PrdSourceArg {
    #[default]
    Local,
    Github,
    Azure,
    Both,
}

/// Severity filter for sanitize reports (CLI-local, converted to sanitize::Severity in `lib.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SanitizeSeverityFilter {
    Critical,
    Warning,
    Info,
}

/// CLI-local Role argument (converted to `session::role::Role` in `lib.rs`).
///
/// Kept in this file because the root `build.rs` includes this file directly with
/// `#[path]` and must not pull in the rest of the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[clap(rename_all = "snake_case")]
pub enum RoleArg {
    Implementer,
    Orchestrator,
    Reviewer,
    Docs,
    DevOps,
}

#[derive(Parser)]
#[command(
    name = "maestro",
    version,
    about = "Multi-session Claude Code orchestrator"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Auto-accept review corrections without confirmation.
    /// Session-only; cannot be persisted as a default. ⚠ DANGER:
    /// edits, commits, and pushes are applied without per-suggestion review.
    /// See issue #328 for the full safety rails.
    #[arg(long = "bypass-review", global = true)]
    pub bypass_review: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Run sessions from GitHub issues or a prompt
    Run {
        /// Prompt to send to Claude
        #[arg(short, long)]
        prompt: Option<String>,

        /// GitHub issue number(s), comma-separated
        #[arg(short, long)]
        issue: Option<String>,

        /// Run an issue even when its blocked-by dependencies are open (--issue only)
        #[arg(long)]
        ignore_deps: bool,

        /// Milestone to fetch all issues from
        #[arg(short = 'M', long)]
        milestone: Option<String>,

        /// Model to use (opus, sonnet, haiku)
        #[arg(short, long)]
        model: Option<String>,

        /// Named agent from [agents] to use for spawned sessions
        #[arg(long)]
        agent: Option<String>,

        /// Session mode (orchestrator, vibe, review, or custom)
        #[arg(long)]
        mode: Option<String>,

        /// Max concurrent sessions (overrides config)
        #[arg(long)]
        max_concurrent: Option<usize>,

        /// Resume from previous state after a crash
        #[arg(long)]
        resume: bool,

        /// Skip preflight doctor checks before launching sessions
        #[arg(long)]
        skip_doctor: bool,

        /// Image file(s) to attach as visual context (can be repeated)
        #[arg(long = "image")]
        images: Vec<std::path::PathBuf>,

        /// Exit after all sessions complete (CI/scripting mode, no dashboard return)
        #[arg(long)]
        once: bool,

        /// Continuous mode: auto-advance to next ready issue after each completion (use with --milestone)
        #[arg(short = 'C', long)]
        continuous: bool,

        /// Enable a feature flag (repeatable, e.g. --enable-flag ci_auto_fix)
        #[arg(long = "enable-flag", value_name = "FLAG")]
        enable_flags: Vec<String>,

        /// Disable a feature flag (repeatable, e.g. --disable-flag auto_fork)
        #[arg(long = "disable-flag", value_name = "FLAG")]
        disable_flags: Vec<String>,

        /// Override role classification for the spawned session(s).
        /// If omitted, the role is derived from the prompt text.
        #[arg(long, value_enum)]
        role: Option<RoleArg>,

        /// Skip the startup splash screen
        #[arg(long)]
        no_splash: bool,

        /// Bypass MiniMax 5-hour quota refusal at 95% (use sparingly — the
        /// quota gate exists to prevent the rolling window from being
        /// exhausted by parallel maestro processes).
        #[arg(long)]
        force_quota: bool,
    },
    /// Show queued/pending issues from GitHub
    ///
    /// Rows are listed in scheduling order: priority (P0 first), then
    /// dependency order, then issue number. The summary counts an issue
    /// as ready only when all of its `blocked-by` issues are done.
    Queue,
    /// Add an issue to the work queue manually
    Add {
        /// Issue number to add
        issue_number: u64,
    },
    /// Show current state without TUI
    Status,
    /// Show spending report
    Cost,
    /// Initialize maestro.toml in current directory
    Init {
        /// Re-run technology detection on an existing maestro.toml,
        /// merging detected defaults without overwriting customized keys.
        #[arg(long)]
        reset: bool,
        /// Skip provider prompts/remote detection and write GitHub provider defaults.
        #[arg(long)]
        non_interactive: bool,
    },
    /// Clean orphaned worktrees left by crashed sessions
    Clean {
        /// Show what would be cleaned without actually doing it
        #[arg(long)]
        dry_run: bool,
        /// Remove worktrees of stale sessions: runs whose maestro process
        /// died while the session still showed in-flight work (#1149)
        #[arg(long)]
        stale: bool,
    },
    /// Show session transcript logs
    Logs {
        /// Show full log for a specific session ID
        #[arg(long)]
        session: Option<String>,
        /// Export as JSON
        #[arg(long)]
        export: Option<String>,
    },
    /// Resume interrupted sessions from saved state
    Resume {
        /// Resume a specific session by ID
        #[arg(long)]
        session: Option<String>,

        /// Also resume sessions saved during their first turn (no agent
        /// session yet): they re-run their first prompt and spend again
        #[arg(long)]
        rerun_first_turn: bool,
    },
    /// Test Slack webhook configuration
    TestSlack,
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: Shell,
    },
    /// Check environment setup and required tools
    Doctor,
    /// Scan the repo and write the static insight artifact
    Insight {
        #[command(subcommand)]
        action: InsightAction,
    },
    /// Onboard an existing project to the maestro workflow
    Adapt {
        /// Path to the project to onboard (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        path: std::path::PathBuf,

        /// Preview what would be created without making changes
        #[arg(long)]
        dry_run: bool,

        /// Analyze and plan but do not create GitHub issues
        #[arg(long)]
        no_issues: bool,

        /// Only run Phase 1 (project scanning), output profile as JSON
        #[arg(long)]
        scan_only: bool,

        /// AI model to use for analysis and planning
        #[arg(short, long)]
        model: Option<String>,

        /// Where the PRD lives: local file, GitHub issue, Azure DevOps, or both
        #[arg(long, value_enum, default_value_t = PrdSourceArg::Local)]
        source: PrdSourceArg,
    },
    /// Generate a Product Requirements Document from project analysis
    Prd {
        /// Path to the project (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        path: std::path::PathBuf,

        /// AI model to use for analysis and generation
        #[arg(short, long)]
        model: Option<String>,

        /// Overwrite existing PRD without confirmation
        #[arg(long)]
        force: bool,

        /// Where the PRD lives: local file, GitHub issue, Azure DevOps, or both
        #[arg(long, value_enum, default_value_t = PrdSourceArg::Local)]
        source: PrdSourceArg,
    },
    /// Analyze codebase for dead code and code smells
    Sanitize {
        /// Path to scan (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        path: std::path::PathBuf,

        /// Output format
        #[arg(short, long, value_enum, default_value_t = SanitizeOutputFormat::Text)]
        output: SanitizeOutputFormat,

        /// Minimum severity to report
        #[arg(short, long, value_enum, default_value_t = SanitizeSeverityFilter::Info)]
        severity: SanitizeSeverityFilter,

        /// Skip AI-powered analysis (Phase 2)
        #[arg(long)]
        skip_ai: bool,

        /// AI model to use for analysis
        #[arg(short, long)]
        model: Option<String>,
    },
    /// Run TurboQuant vector quantization benchmarks
    TurboQuant {
        #[command(subcommand)]
        action: TurboQuantAction,
    },
    /// Generate man page (hidden, for packaging)
    #[command(hide = true)]
    Mangen {
        /// Output directory for man page
        out_dir: std::path::PathBuf,
    },
    /// Manage and launch team orchestration presets
    Team {
        #[command(subcommand)]
        action: TeamSubcommand,
    },
    /// Render canonical command templates per provider and track drift.
    SyncTemplates {
        /// Filter to a single provider id (default: all configured providers)
        #[arg(long)]
        provider: Option<String>,

        /// CI mode: exit 1 on drift, print unified diff to stderr. Does not write.
        #[arg(long)]
        check: bool,

        /// Print intended writes without touching the filesystem.
        #[arg(long)]
        dry_run: bool,
    },
    /// Trust this workspace's maestro config so its commands may run
    Trust {
        /// Record consent without the interactive confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Revoke workspace trust for this directory's maestro config
    Untrust,
}

/// Output format for TurboQuant benchmark reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BenchmarkOutputFormat {
    Text,
    Json,
}

#[derive(Subcommand)]
pub enum InsightAction {
    /// Generate the static insight artifact (docs/insight/scan.json)
    Scan,
}

#[derive(Subcommand)]
pub enum TurboQuantAction {
    /// Run compression benchmarks
    Benchmark {
        /// Vector dimensionality
        #[arg(long, default_value_t = 768)]
        dim: usize,
        /// Number of vectors to benchmark
        #[arg(long, default_value_t = 1000)]
        count: usize,
        /// Bit width for quantization
        #[arg(long, default_value_t = 4)]
        bits: u8,
        /// Output format
        #[arg(long, value_enum, default_value_t = BenchmarkOutputFormat::Text)]
        output: BenchmarkOutputFormat,
    },
}

#[allow(dead_code)]
pub fn generate_completions<W: std::io::Write>(shell: Shell, out: &mut W) {
    use clap::CommandFactory;
    use clap_complete::generate;

    let mut cmd = completion_command(Cli::command());
    generate(shell, &mut cmd, "maestro", out);
}

/// `clap_complete` lists every subcommand, hidden or not (#1787), and clap
/// cannot remove a subcommand, so rebuild the top level with visible ones only.
// ponytail: top level only (the only hidden command today); recurse if a nested one is hidden.
fn completion_command(full: clap::Command) -> clap::Command {
    let mut cmd = clap::Command::new("maestro")
        .version(env!("CARGO_PKG_VERSION"))
        .args(full.get_arguments().cloned())
        .subcommands(full.get_subcommands().filter(|s| !s.is_hide_set()).cloned());
    if let Some(about) = full.get_about() {
        cmd = cmd.about(about.clone());
    }
    cmd
}

#[allow(dead_code)]
pub fn cmd_completions(shell: Shell) -> anyhow::Result<()> {
    generate_completions(shell, &mut std::io::stdout());
    Ok(())
}

pub fn cmd_mangen(out_dir: &std::path::Path) -> anyhow::Result<()> {
    use clap::CommandFactory;

    std::fs::create_dir_all(out_dir)?;
    let cmd = Cli::command();
    let man = clap_mangen::Man::new(cmd);
    let mut buffer = Vec::new();
    man.render(&mut buffer)?;
    std::fs::write(out_dir.join("maestro.1"), buffer)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::path::{Path, PathBuf};

    // ------------------------------------------------------------------
    // Clap struct integrity
    // ------------------------------------------------------------------

    #[test]
    fn cli_debug_assert() {
        <Cli as clap::CommandFactory>::command().debug_assert();
    }

    #[test]
    fn queue_help_documents_row_order() {
        let cmd = <Cli as clap::CommandFactory>::command();
        let queue = cmd
            .find_subcommand("queue")
            .expect("queue subcommand exists");
        let help = queue
            .get_long_about()
            .or_else(|| queue.get_about())
            .expect("queue has help text")
            .to_string();
        assert!(
            help.contains("P0 first") && help.contains("dependency order"),
            "queue --help should document row ordering, got: {help}"
        );
    }

    // ------------------------------------------------------------------
    // Init subcommand parsing (#505)
    // ------------------------------------------------------------------

    #[test]
    fn init_subcommand_no_flag_parses_reset_false() {
        let cli = Cli::try_parse_from(["maestro", "init"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Init {
                reset: false,
                non_interactive: false,
            })
        ));
    }

    #[test]
    fn init_subcommand_reset_flag_parses_reset_true() {
        let cli = Cli::try_parse_from(["maestro", "init", "--reset"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Init {
                reset: true,
                non_interactive: false,
            })
        ));
    }

    #[test]
    fn init_subcommand_non_interactive_parses_true() {
        let cli = Cli::try_parse_from(["maestro", "init", "--non-interactive"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Init {
                reset: false,
                non_interactive: true,
            })
        ));
    }

    // ------------------------------------------------------------------
    // Completions subcommand parsing
    // ------------------------------------------------------------------

    #[test]
    fn completions_subcommand_accepts_bash() {
        let cli = Cli::try_parse_from(["maestro", "completions", "bash"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Completions { shell: Shell::Bash })
        ));
    }

    #[test]
    fn completions_subcommand_accepts_zsh() {
        let cli = Cli::try_parse_from(["maestro", "completions", "zsh"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Completions { shell: Shell::Zsh })
        ));
    }

    #[test]
    fn completions_subcommand_accepts_fish() {
        let cli = Cli::try_parse_from(["maestro", "completions", "fish"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Completions { shell: Shell::Fish })
        ));
    }

    #[test]
    fn completions_subcommand_rejects_invalid_shell() {
        let result = Cli::try_parse_from(["maestro", "completions", "invalid-shell"]);
        assert!(result.is_err(), "invalid shell must be rejected by clap");
    }

    // ------------------------------------------------------------------
    // Mangen subcommand parsing
    // ------------------------------------------------------------------

    #[test]
    fn mangen_subcommand_parses_out_dir() {
        let cli = Cli::try_parse_from(["maestro", "mangen", "/tmp/man"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Mangen { out_dir }) if out_dir.as_path() == std::path::Path::new("/tmp/man")
        ));
    }

    #[test]
    fn mangen_subcommand_requires_out_dir_argument() {
        let result = Cli::try_parse_from(["maestro", "mangen"]);
        assert!(result.is_err(), "mangen without out_dir must fail");
    }

    #[test]
    fn mangen_is_hidden_from_help() {
        let help = <Cli as clap::CommandFactory>::command()
            .render_help()
            .to_string();
        assert!(
            !help.contains("mangen"),
            "mangen must not appear in --help output"
        );
    }

    // ------------------------------------------------------------------
    // generate_completions output
    // ------------------------------------------------------------------

    #[test]
    fn completions_bash_output_contains_program_name() {
        let mut buf = Vec::<u8>::new();
        generate_completions(Shell::Bash, &mut buf);
        let script = String::from_utf8(buf).expect("bash output must be valid UTF-8");
        assert!(
            script.contains("maestro"),
            "bash completion must reference the binary name 'maestro'"
        );
    }

    #[test]
    fn completions_zsh_output_is_non_empty() {
        let mut buf = Vec::<u8>::new();
        generate_completions(Shell::Zsh, &mut buf);
        assert!(!buf.is_empty());
    }

    #[test]
    fn completions_fish_output_is_valid_utf8() {
        let mut buf = Vec::<u8>::new();
        generate_completions(Shell::Fish, &mut buf);
        assert!(
            String::from_utf8(buf).is_ok(),
            "fish completion output must be valid UTF-8"
        );
    }

    #[test]
    fn completions_hide_hidden_subcommands() {
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
            let mut buf = Vec::<u8>::new();
            generate_completions(shell, &mut buf);
            let script = String::from_utf8(buf).expect("completion output must be valid UTF-8");
            assert!(
                !script.contains("mangen"),
                "{shell:?} completions must not offer the hidden `mangen` subcommand"
            );
            assert!(
                script.contains("completions") && script.contains("bypass-review"),
                "{shell:?} completions must still offer visible subcommands and flags"
            );
        }
    }

    // ------------------------------------------------------------------
    // cmd_mangen filesystem behavior
    // ------------------------------------------------------------------

    #[test]
    fn mangen_file_is_named_after_binary() {
        let dir = tempfile::TempDir::new().unwrap();
        cmd_mangen(dir.path()).unwrap();
        assert!(
            dir.path().join("maestro.1").exists(),
            "man page file must be named maestro.1"
        );
    }

    #[test]
    fn mangen_output_contains_roff_title_heading() {
        let dir = tempfile::TempDir::new().unwrap();
        cmd_mangen(dir.path()).unwrap();
        let contents = std::fs::read_to_string(dir.path().join("maestro.1")).unwrap();
        assert!(!contents.is_empty(), "man page must not be empty");
        assert!(
            contents.contains(".TH"),
            "man page must contain roff .TH macro"
        );
    }

    // ------------------------------------------------------------------
    // --once flag parsing
    // ------------------------------------------------------------------

    #[test]
    fn run_ignore_deps_flag_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "run", "--issue", "3"]).unwrap();
        if let Some(Commands::Run { ignore_deps, .. }) = cli.command {
            assert!(!ignore_deps, "--ignore-deps must default to false");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_ignore_deps_flag_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "run", "--issue", "3", "--ignore-deps"]).unwrap();
        if let Some(Commands::Run { ignore_deps, .. }) = cli.command {
            assert!(ignore_deps, "--ignore-deps must be true when provided");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_ignore_deps_is_listed_in_run_help() {
        let help = <Cli as clap::CommandFactory>::command()
            .find_subcommand_mut("run")
            .expect("run subcommand exists")
            .render_help()
            .to_string();
        assert!(
            help.contains("--ignore-deps"),
            "--ignore-deps must appear in `maestro run --help`"
        );
    }

    #[test]
    fn run_once_flag_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello"]).unwrap();
        if let Some(Commands::Run { once, .. }) = cli.command {
            assert!(!once, "--once must default to false");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_once_flag_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "--once"]).unwrap();
        if let Some(Commands::Run { once, .. }) = cli.command {
            assert!(once, "--once must be true when flag is provided");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_once_flag_is_false_with_issue_only() {
        let cli = Cli::try_parse_from(["maestro", "run", "--issue", "42"]).unwrap();
        if let Some(Commands::Run { once, .. }) = cli.command {
            assert!(
                !once,
                "--once must default to false when only --issue is given"
            );
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_once_flag_coexists_with_other_flags() {
        let cli = Cli::try_parse_from([
            "maestro", "run", "--prompt", "x", "--once", "--model", "haiku", "--resume",
        ])
        .unwrap();
        if let Some(Commands::Run {
            once,
            model,
            resume,
            ..
        }) = cli.command
        {
            assert!(once);
            assert_eq!(model.as_deref(), Some("haiku"));
            assert!(resume);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_agent_override_parses_value() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "--agent", "opencode"])
                .unwrap();
        if let Some(Commands::Run { agent, .. }) = cli.command {
            assert_eq!(agent.as_deref(), Some("opencode"));
        } else {
            panic!("Expected Commands::Run");
        }
    }

    // ------------------------------------------------------------------
    // --continuous / -C flag parsing
    // ------------------------------------------------------------------

    #[test]
    fn run_continuous_flag_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello"]).unwrap();
        if let Some(Commands::Run { continuous, .. }) = cli.command {
            assert!(!continuous, "--continuous must default to false");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_continuous_long_flag_is_set_when_provided() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "--continuous"]).unwrap();
        if let Some(Commands::Run { continuous, .. }) = cli.command {
            assert!(
                continuous,
                "--continuous must be true when flag is provided"
            );
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_continuous_short_flag_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "-C"]).unwrap();
        if let Some(Commands::Run { continuous, .. }) = cli.command {
            assert!(continuous, "-C must set continuous to true");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_continuous_coexists_with_once_flag() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "x", "--continuous", "--once"])
                .unwrap();
        if let Some(Commands::Run {
            continuous, once, ..
        }) = cli.command
        {
            assert!(continuous, "--continuous must be true");
            assert!(once, "--once must be true");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    // ------------------------------------------------------------------
    // --enable-flag / --disable-flag parsing (Issue #143)
    // ------------------------------------------------------------------

    #[test]
    fn run_enable_flag_parses_single_value() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--enable-flag",
            "ci_auto_fix",
        ])
        .unwrap();
        if let Some(Commands::Run { enable_flags, .. }) = cli.command {
            assert_eq!(enable_flags, vec!["ci_auto_fix"]);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_disable_flag_parses_single_value() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--disable-flag",
            "auto_fork",
        ])
        .unwrap();
        if let Some(Commands::Run { disable_flags, .. }) = cli.command {
            assert_eq!(disable_flags, vec!["auto_fork"]);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_enable_flag_accumulates_multiple_values() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--enable-flag",
            "ci_auto_fix",
            "--enable-flag",
            "review_council",
        ])
        .unwrap();
        if let Some(Commands::Run { enable_flags, .. }) = cli.command {
            assert_eq!(enable_flags, vec!["ci_auto_fix", "review_council"]);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_disable_flag_accumulates_multiple_values() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--disable-flag",
            "continuous_mode",
            "--disable-flag",
            "auto_fork",
        ])
        .unwrap();
        if let Some(Commands::Run { disable_flags, .. }) = cli.command {
            assert_eq!(disable_flags, vec!["continuous_mode", "auto_fork"]);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_enable_and_disable_flags_coexist() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--enable-flag",
            "ci_auto_fix",
            "--disable-flag",
            "auto_fork",
        ])
        .unwrap();
        if let Some(Commands::Run {
            enable_flags,
            disable_flags,
            ..
        }) = cli.command
        {
            assert_eq!(enable_flags, vec!["ci_auto_fix"]);
            assert_eq!(disable_flags, vec!["auto_fork"]);
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_flags_default_to_empty_vecs() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello"]).unwrap();
        if let Some(Commands::Run {
            enable_flags,
            disable_flags,
            ..
        }) = cli.command
        {
            assert!(enable_flags.is_empty());
            assert!(disable_flags.is_empty());
        } else {
            panic!("Expected Commands::Run");
        }
    }

    // ------------------------------------------------------------------
    // Prd subcommand parsing
    // ------------------------------------------------------------------

    #[test]
    fn prd_subcommand_parses_with_no_flags() {
        let cli = Cli::try_parse_from(["maestro", "prd"]).unwrap();
        assert!(matches!(cli.command, Some(Commands::Prd { .. })));
    }

    #[test]
    fn prd_path_defaults_to_current_dir() {
        let cli = Cli::try_parse_from(["maestro", "prd"]).unwrap();
        if let Some(Commands::Prd { path, .. }) = cli.command {
            assert_eq!(path, PathBuf::from("."));
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_force_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "prd"]).unwrap();
        if let Some(Commands::Prd { force, .. }) = cli.command {
            assert!(!force);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_force_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "prd", "--force"]).unwrap();
        if let Some(Commands::Prd { force, .. }) = cli.command {
            assert!(force);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_model_accepts_value() {
        let cli = Cli::try_parse_from(["maestro", "prd", "--model", "opus"]).unwrap();
        if let Some(Commands::Prd { model, .. }) = cli.command {
            assert_eq!(model.as_deref(), Some("opus"));
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn mangen_fails_on_unwritable_path() {
        let result = cmd_mangen(Path::new("/nonexistent/path/maestro-test-qa-9f3a"));
        assert!(
            result.is_err(),
            "mangen must fail when out_dir cannot be created"
        );
    }

    // ------------------------------------------------------------------
    // Sanitize subcommand parsing
    // ------------------------------------------------------------------

    #[test]
    fn sanitize_subcommand_parses_with_no_flags() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        assert!(matches!(cli.command, Some(Commands::Sanitize { .. })));
    }

    #[test]
    fn sanitize_output_defaults_to_text() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        if let Some(Commands::Sanitize { output, .. }) = cli.command {
            assert_eq!(output, SanitizeOutputFormat::Text);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_output_accepts_json() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--output", "json"]).unwrap();
        if let Some(Commands::Sanitize { output, .. }) = cli.command {
            assert_eq!(output, SanitizeOutputFormat::Json);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_output_accepts_markdown() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--output", "markdown"]).unwrap();
        if let Some(Commands::Sanitize { output, .. }) = cli.command {
            assert_eq!(output, SanitizeOutputFormat::Markdown);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_output_rejects_invalid_value() {
        let result = Cli::try_parse_from(["maestro", "sanitize", "--output", "html"]);
        assert!(result.is_err(), "--output html must be rejected by clap");
    }

    #[test]
    fn sanitize_severity_defaults_to_info() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        if let Some(Commands::Sanitize { severity, .. }) = cli.command {
            assert_eq!(severity, SanitizeSeverityFilter::Info);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_severity_accepts_warning() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--severity", "warning"]).unwrap();
        if let Some(Commands::Sanitize { severity, .. }) = cli.command {
            assert_eq!(severity, SanitizeSeverityFilter::Warning);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_severity_accepts_critical() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--severity", "critical"]).unwrap();
        if let Some(Commands::Sanitize { severity, .. }) = cli.command {
            assert_eq!(severity, SanitizeSeverityFilter::Critical);
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_severity_rejects_invalid_value() {
        let result = Cli::try_parse_from(["maestro", "sanitize", "--severity", "bogus"]);
        assert!(result.is_err());
    }

    #[test]
    fn sanitize_skip_ai_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        if let Some(Commands::Sanitize { skip_ai, .. }) = cli.command {
            assert!(!skip_ai, "--skip-ai must default to false");
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_skip_ai_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--skip-ai"]).unwrap();
        if let Some(Commands::Sanitize { skip_ai, .. }) = cli.command {
            assert!(skip_ai, "--skip-ai must be true when flag is provided");
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_model_defaults_to_none() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        if let Some(Commands::Sanitize { model, .. }) = cli.command {
            assert!(model.is_none());
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_model_accepts_value() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--model", "opus"]).unwrap();
        if let Some(Commands::Sanitize { model, .. }) = cli.command {
            assert_eq!(model.as_deref(), Some("opus"));
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_path_defaults_to_current_dir() {
        let cli = Cli::try_parse_from(["maestro", "sanitize"]).unwrap();
        if let Some(Commands::Sanitize { path, .. }) = cli.command {
            assert_eq!(path, PathBuf::from("."));
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_path_accepts_value() {
        let cli = Cli::try_parse_from(["maestro", "sanitize", "--path", "/src"]).unwrap();
        if let Some(Commands::Sanitize { path, .. }) = cli.command {
            assert_eq!(path, PathBuf::from("/src"));
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    #[test]
    fn sanitize_all_flags_coexist() {
        let cli = Cli::try_parse_from([
            "maestro",
            "sanitize",
            "--path",
            "/project",
            "--output",
            "json",
            "--severity",
            "warning",
            "--skip-ai",
            "--model",
            "haiku",
        ])
        .unwrap();
        if let Some(Commands::Sanitize {
            path,
            output,
            severity,
            skip_ai,
            model,
        }) = cli.command
        {
            assert_eq!(path, PathBuf::from("/project"));
            assert_eq!(output, SanitizeOutputFormat::Json);
            assert_eq!(severity, SanitizeSeverityFilter::Warning);
            assert!(skip_ai);
            assert_eq!(model.as_deref(), Some("haiku"));
        } else {
            panic!("Expected Commands::Sanitize");
        }
    }

    // ------------------------------------------------------------------
    // Adapt subcommand parsing
    // ------------------------------------------------------------------

    #[test]
    fn adapt_subcommand_parses_with_no_flags() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        assert!(matches!(cli.command, Some(Commands::Adapt { .. })));
    }

    #[test]
    fn adapt_path_defaults_to_current_dir() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        if let Some(Commands::Adapt { path, .. }) = cli.command {
            assert_eq!(path, PathBuf::from("."));
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_path_accepts_value() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--path", "/project"]).unwrap();
        if let Some(Commands::Adapt { path, .. }) = cli.command {
            assert_eq!(path, PathBuf::from("/project"));
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_dry_run_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        if let Some(Commands::Adapt { dry_run, .. }) = cli.command {
            assert!(!dry_run);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_dry_run_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--dry-run"]).unwrap();
        if let Some(Commands::Adapt { dry_run, .. }) = cli.command {
            assert!(dry_run);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_no_issues_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        if let Some(Commands::Adapt { no_issues, .. }) = cli.command {
            assert!(!no_issues);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_no_issues_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--no-issues"]).unwrap();
        if let Some(Commands::Adapt { no_issues, .. }) = cli.command {
            assert!(no_issues);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_scan_only_defaults_to_false() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        if let Some(Commands::Adapt { scan_only, .. }) = cli.command {
            assert!(!scan_only);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_scan_only_is_set_when_provided() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--scan-only"]).unwrap();
        if let Some(Commands::Adapt { scan_only, .. }) = cli.command {
            assert!(scan_only);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_model_defaults_to_none() {
        let cli = Cli::try_parse_from(["maestro", "adapt"]).unwrap();
        if let Some(Commands::Adapt { model, .. }) = cli.command {
            assert!(model.is_none());
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn adapt_model_accepts_value() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--model", "opus"]).unwrap();
        if let Some(Commands::Adapt { model, .. }) = cli.command {
            assert_eq!(model.as_deref(), Some("opus"));
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    // --- Issue #390: --source flag ---

    #[test]
    fn prd_source_defaults_to_local() {
        let cli = Cli::try_parse_from(["maestro", "prd"]).unwrap();
        if let Some(Commands::Prd { source, .. }) = cli.command {
            assert_eq!(source, PrdSourceArg::Local);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_source_accepts_github() {
        let cli = Cli::try_parse_from(["maestro", "prd", "--source", "github"]).unwrap();
        if let Some(Commands::Prd { source, .. }) = cli.command {
            assert_eq!(source, PrdSourceArg::Github);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_source_accepts_azure() {
        let cli = Cli::try_parse_from(["maestro", "prd", "--source", "azure"]).unwrap();
        if let Some(Commands::Prd { source, .. }) = cli.command {
            assert_eq!(source, PrdSourceArg::Azure);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn prd_source_accepts_both() {
        let cli = Cli::try_parse_from(["maestro", "prd", "--source", "both"]).unwrap();
        if let Some(Commands::Prd { source, .. }) = cli.command {
            assert_eq!(source, PrdSourceArg::Both);
        } else {
            panic!("Expected Commands::Prd");
        }
    }

    #[test]
    fn adapt_source_flag_works_too() {
        let cli = Cli::try_parse_from(["maestro", "adapt", "--source", "github"]).unwrap();
        if let Some(Commands::Adapt { source, .. }) = cli.command {
            assert_eq!(source, PrdSourceArg::Github);
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    #[test]
    fn prd_source_invalid_value_is_rejected() {
        let result = Cli::try_parse_from(["maestro", "prd", "--source", "trello"]);
        assert!(result.is_err(), "unknown source should be rejected by clap");
    }

    #[test]
    fn adapt_all_flags_coexist() {
        let cli = Cli::try_parse_from([
            "maestro",
            "adapt",
            "--path",
            "/project",
            "--dry-run",
            "--no-issues",
            "--scan-only",
            "--model",
            "haiku",
        ])
        .unwrap();
        if let Some(Commands::Adapt {
            path,
            dry_run,
            no_issues,
            scan_only,
            model,
            ..
        }) = cli.command
        {
            assert_eq!(path, PathBuf::from("/project"));
            assert!(dry_run);
            assert!(no_issues);
            assert!(scan_only);
            assert_eq!(model.as_deref(), Some("haiku"));
        } else {
            panic!("Expected Commands::Adapt");
        }
    }

    // ------------------------------------------------------------------
    // --role flag parsing (Issue #538)
    // ------------------------------------------------------------------

    #[test]
    fn run_role_flag_defaults_to_none() {
        let cli = Cli::try_parse_from(["maestro", "run", "--prompt", "hello"]).unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert!(role.is_none(), "--role must default to None");
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_accepts_orchestrator() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--role",
            "orchestrator",
        ])
        .unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert_eq!(role, Some(RoleArg::Orchestrator));
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_accepts_implementer() {
        let cli = Cli::try_parse_from([
            "maestro",
            "run",
            "--prompt",
            "hello",
            "--role",
            "implementer",
        ])
        .unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert_eq!(role, Some(RoleArg::Implementer));
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_accepts_reviewer() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "x", "--role", "reviewer"]).unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert_eq!(role, Some(RoleArg::Reviewer));
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_accepts_docs() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "x", "--role", "docs"]).unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert_eq!(role, Some(RoleArg::Docs));
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_accepts_dev_ops_snake_case() {
        let cli =
            Cli::try_parse_from(["maestro", "run", "--prompt", "x", "--role", "dev_ops"]).unwrap();
        if let Some(Commands::Run { role, .. }) = cli.command {
            assert_eq!(
                role,
                Some(RoleArg::DevOps),
                "--role dev_ops must parse as DevOps"
            );
        } else {
            panic!("Expected Commands::Run");
        }
    }

    #[test]
    fn run_role_flag_rejects_invalid_value() {
        let result =
            Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "--role", "bogus"]);
        assert!(result.is_err(), "--role bogus must be rejected by clap");
    }

    #[test]
    fn run_role_flag_rejects_devops_without_underscore() {
        // clap rename_all = "snake_case" exposes "dev_ops" only, not "devops".
        let result =
            Cli::try_parse_from(["maestro", "run", "--prompt", "hello", "--role", "devops"]);
        assert!(
            result.is_err(),
            "--role devops (without underscore) must be rejected; only dev_ops is valid"
        );
    }

    #[test]
    fn resume_subcommand_has_no_role_flag() {
        // Resume inherits the saved session's role; --role on resume is intentionally not exposed.
        let result = Cli::try_parse_from(["maestro", "resume", "--role", "orchestrator"]);
        assert!(
            result.is_err(),
            "resume must NOT accept --role (saved role is inherited)"
        );
    }

    #[test]
    fn resume_help_names_rerun_first_turn_flag() {
        // #1424: re-running a first turn spends again, so it is opt-in.
        let mut cmd = <Cli as clap::CommandFactory>::command();
        let help = cmd
            .find_subcommand_mut("resume")
            .expect("resume subcommand")
            .render_help()
            .to_string();
        assert!(help.contains("--rerun-first-turn"), "{help}");

        let cli = Cli::try_parse_from(["maestro", "resume", "--rerun-first-turn"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Resume {
                rerun_first_turn: true,
                ..
            })
        ));
        let cli = Cli::try_parse_from(["maestro", "resume"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Resume {
                rerun_first_turn: false,
                ..
            })
        ));
    }

    // ------------------------------------------------------------------
    // `team` subcommand parsing (#665)
    // ------------------------------------------------------------------

    #[test]
    fn team_list_no_flags_parses_with_json_false() {
        let cli = Cli::try_parse_from(["maestro", "team", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Team {
                action: TeamSubcommand::List { json: false }
            })
        ));
    }

    #[test]
    fn team_list_json_flag_parses_true() {
        let cli = Cli::try_parse_from(["maestro", "team", "list", "--json"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Team {
                action: TeamSubcommand::List { json: true }
            })
        ));
    }

    #[test]
    fn team_new_minimal_requires_name_and_extends() {
        let cli = Cli::try_parse_from([
            "maestro",
            "team",
            "new",
            "my-team",
            "--extends",
            "default-coder",
        ])
        .unwrap();
        match cli.command {
            Some(Commands::Team {
                action:
                    TeamSubcommand::New {
                        name,
                        extends,
                        tier,
                        implementer,
                        reviewer,
                        docs,
                    },
            }) => {
                assert_eq!(name, "my-team");
                assert_eq!(extends, "default-coder");
                assert_eq!(tier, TeamTier::User);
                assert!(implementer.is_none());
                assert!(reviewer.is_none());
                assert!(docs.is_none());
            }
            _ => panic!("expected Commands::Team::New"),
        }
    }

    #[test]
    fn team_new_with_role_overrides_parses_each() {
        let cli = Cli::try_parse_from([
            "maestro",
            "team",
            "new",
            "fast",
            "--extends",
            "default-coder",
            "--tier",
            "project",
            "--implementer",
            "opencode",
            "--reviewer",
            "claude",
            "--docs",
            "claude",
        ])
        .unwrap();
        match cli.command {
            Some(Commands::Team {
                action:
                    TeamSubcommand::New {
                        tier,
                        implementer,
                        reviewer,
                        docs,
                        ..
                    },
            }) => {
                assert_eq!(tier, TeamTier::Project);
                assert_eq!(implementer.as_deref(), Some("opencode"));
                assert_eq!(reviewer.as_deref(), Some("claude"));
                assert_eq!(docs.as_deref(), Some("claude"));
            }
            _ => panic!("expected Commands::Team::New"),
        }
    }

    #[test]
    fn team_new_without_extends_is_rejected() {
        let result = Cli::try_parse_from(["maestro", "team", "new", "x"]);
        assert!(result.is_err(), "--extends is required");
    }

    #[test]
    fn team_launch_with_single_issue_parses() {
        let cli = Cli::try_parse_from([
            "maestro",
            "team",
            "launch",
            "default-coder",
            "--issue",
            "42",
        ])
        .unwrap();
        match cli.command {
            Some(Commands::Team {
                action:
                    TeamSubcommand::Launch {
                        preset,
                        issue,
                        issues,
                        yes,
                        max_parallel,
                    },
            }) => {
                assert_eq!(preset, "default-coder");
                assert_eq!(issue, Some(42));
                assert!(issues.is_empty());
                assert!(!yes);
                assert_eq!(max_parallel, 3);
            }
            _ => panic!("expected Commands::Team::Launch"),
        }
    }

    #[test]
    fn team_launch_with_comma_delimited_issues_parses_vec() {
        let cli = Cli::try_parse_from([
            "maestro",
            "team",
            "launch",
            "default-coder",
            "--issues",
            "1,2,3",
        ])
        .unwrap();
        match cli.command {
            Some(Commands::Team {
                action: TeamSubcommand::Launch { issue, issues, .. },
            }) => {
                assert!(issue.is_none());
                assert_eq!(issues, vec![1u64, 2, 3]);
            }
            _ => panic!("expected Commands::Team::Launch"),
        }
    }

    #[test]
    fn team_launch_issue_and_issues_are_mutually_exclusive() {
        let result = Cli::try_parse_from([
            "maestro",
            "team",
            "launch",
            "default-coder",
            "--issue",
            "1",
            "--issues",
            "2,3",
        ]);
        assert!(
            result.is_err(),
            "--issue and --issues must conflict per clap conflicts_with"
        );
    }

    #[test]
    fn team_launch_yes_flag_parses_true() {
        let cli =
            Cli::try_parse_from(["maestro", "team", "launch", "default-coder", "--yes"]).unwrap();
        match cli.command {
            Some(Commands::Team {
                action: TeamSubcommand::Launch { yes, .. },
            }) => assert!(yes),
            _ => panic!("expected Commands::Team::Launch"),
        }
    }

    #[test]
    fn team_launch_max_parallel_overrides_default() {
        let cli = Cli::try_parse_from([
            "maestro",
            "team",
            "launch",
            "default-coder",
            "--max-parallel",
            "5",
        ])
        .unwrap();
        match cli.command {
            Some(Commands::Team {
                action: TeamSubcommand::Launch { max_parallel, .. },
            }) => assert_eq!(max_parallel, 5),
            _ => panic!("expected Commands::Team::Launch"),
        }
    }

    #[test]
    fn team_manage_no_flag_parses_list_false() {
        let cli = Cli::try_parse_from(["maestro", "team", "manage"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Team {
                action: TeamSubcommand::Manage { list: false }
            })
        ));
    }

    #[test]
    fn team_manage_list_flag_parses_true() {
        let cli = Cli::try_parse_from(["maestro", "team", "manage", "--list"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Team {
                action: TeamSubcommand::Manage { list: true }
            })
        ));
    }

    #[test]
    fn team_explain_requires_name() {
        let result = Cli::try_parse_from(["maestro", "team", "explain"]);
        assert!(result.is_err(), "team explain must require a name argument");
    }

    #[test]
    fn team_explain_with_name_parses_with_json_false() {
        let cli = Cli::try_parse_from(["maestro", "team", "explain", "default-coder"]).unwrap();
        match cli.command {
            Some(Commands::Team {
                action: TeamSubcommand::Explain { name, json },
            }) => {
                assert_eq!(name, "default-coder");
                assert!(!json);
            }
            _ => panic!("expected Commands::Team::Explain"),
        }
    }

    #[test]
    fn team_explain_json_flag_parses_true() {
        let cli =
            Cli::try_parse_from(["maestro", "team", "explain", "default-coder", "--json"]).unwrap();
        match cli.command {
            Some(Commands::Team {
                action: TeamSubcommand::Explain { json: true, .. },
            }) => {}
            _ => panic!("expected Commands::Team::Explain with json=true"),
        }
    }

    // ------------------------------------------------------------------
    // SyncTemplates subcommand parsing (#706)
    // ------------------------------------------------------------------

    #[test]
    fn sync_templates_subcommand_parses_with_no_flags() {
        let cli = Cli::try_parse_from(["maestro", "sync-templates"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::SyncTemplates {
                provider: None,
                check: false,
                dry_run: false,
            })
        ));
    }

    #[test]
    fn sync_templates_subcommand_accepts_check_flag() {
        let cli = Cli::try_parse_from(["maestro", "sync-templates", "--check"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::SyncTemplates { check: true, .. })
        ));
    }

    #[test]
    fn sync_templates_subcommand_accepts_dry_run_flag() {
        let cli = Cli::try_parse_from(["maestro", "sync-templates", "--dry-run"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::SyncTemplates { dry_run: true, .. })
        ));
    }

    #[test]
    fn sync_templates_subcommand_accepts_provider_with_value() {
        let cli =
            Cli::try_parse_from(["maestro", "sync-templates", "--provider", "claude"]).unwrap();
        match cli.command {
            Some(Commands::SyncTemplates {
                provider: Some(p), ..
            }) => assert_eq!(p, "claude"),
            _ => panic!("expected SyncTemplates with provider=Some(claude)"),
        }
    }

    #[test]
    fn sync_templates_subcommand_rejects_provider_without_value() {
        let result = Cli::try_parse_from(["maestro", "sync-templates", "--provider"]);
        assert!(
            result.is_err(),
            "--provider without a value must be rejected by clap"
        );
    }
}
