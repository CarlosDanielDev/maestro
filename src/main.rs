#![warn(clippy::needless_pass_by_ref_mut)]
#![warn(clippy::redundant_clone)]
#![warn(clippy::significant_drop_tightening)]
#![warn(clippy::fallible_impl_from)]
#![warn(clippy::path_buf_push_overwrite)]
#![warn(clippy::branches_sharing_code)]

// Core modules live in `maestro-core` and the TUI in `maestro-tui` (ADR 006);
// these imports keep the `crate::<module>` paths used by the TUI launchers
// resolving. The headless CLI lives in `maestro-cli` (#1307).
pub use maestro_core::agent_provider;
mod commands;
use maestro_core::config;
use maestro_core::continuous;
use maestro_core::doctor;
use maestro_core::flags;
#[cfg(test)]
use maestro_core::gates;
mod init_prompter;
use maestro_core::modes;
use maestro_core::prompts;
use maestro_core::provider;
use maestro_core::session;
use maestro_core::state;
#[cfg(test)]
use maestro_core::templates;
#[cfg(test)]
use maestro_core::updater;
use maestro_core::work;
use maestro_tui::tui;

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
use maestro_core::{adapt, orchestration, turboquant};

use clap::Parser;
use commands::*;
use maestro_cli::cli::{Cli, Commands};

/// Cross-platform log writer that falls back to `io::sink()` if the log file
/// cannot be opened (avoids the `/dev/null` panic on non-Unix platforms).
enum LogWriter {
    File(std::fs::File),
    Sink(std::io::Sink),
}

impl std::io::Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::File(f) => f.write(buf),
            Self::Sink(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::File(f) => f.flush(),
            Self::Sink(s) => s.flush(),
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("maestro=debug")
        .with_writer(|| -> LogWriter {
            match std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("maestro.log")
            {
                Ok(f) => LogWriter::File(f),
                Err(e) => {
                    eprintln!("Warning: cannot open maestro.log: {e}");
                    LogWriter::Sink(std::io::sink())
                }
            }
        })
        .init();

    let cli = Cli::parse();

    // Skip migration on commands that never load config — they shouldn't pay
    // for the stat even if it's cheap. `init` writes a fresh template that
    // already contains the new defaults, so migration would be a no-op there.
    if !matches!(
        &cli.command,
        Some(Commands::Completions { .. })
            | Some(Commands::Mangen { .. })
            | Some(Commands::Init { .. })
    ) {
        config::run_startup_migration(std::path::Path::new("maestro.toml"));
    }

    // Subcommands that open the TUI run here; the rest are headless and
    // live in `maestro-cli` (#1307).
    let result: anyhow::Result<()> = match cli.command {
        Some(Commands::Resume {
            session,
            rerun_first_turn,
        }) => cmd_resume(session, rerun_first_turn).await,
        Some(Commands::Run {
            prompt,
            issue,
            milestone,
            model,
            agent,
            mode,
            max_concurrent,
            resume,
            skip_doctor,
            images,
            once,
            continuous,
            enable_flags,
            disable_flags,
            role,
            no_splash,
            force_quota,
            ignore_deps,
        }) => {
            cmd_run(
                prompt,
                issue,
                milestone,
                model,
                agent,
                mode,
                max_concurrent,
                resume,
                skip_doctor,
                images,
                once,
                continuous,
                enable_flags,
                disable_flags,
                role.map(Into::into),
                no_splash,
                cli.bypass_review,
                force_quota,
                ignore_deps,
            )
            .await
        }
        None => cmd_dashboard().await,
        Some(command) => {
            maestro_cli::dispatch(command, &mut init_prompter::TerminalInitPrompter).await
        }
    };

    if let Err(err) = result {
        // #1699: with RUST_BACKTRACE=1, anyhow's default `Debug` rendering
        // appends a `Stack backtrace:` section; on the stripped release build
        // every frame is `<unknown>`. An error returned from a command is
        // reported to the user, so print it as one `Error:` line with its
        // cause chain (`{:#}`) and no backtrace. `MAESTRO_BACKTRACE=1` brings
        // anyhow's full rendering back for debugging. Panics are untouched.
        if std::env::var_os("MAESTRO_BACKTRACE").is_some_and(|v| v == "1") {
            eprintln!("Error: {err:?}");
        } else {
            eprintln!("Error: {err:#}");
        }
        std::process::exit(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::commands::setup::setup_app_from_config;
    use crate::config::{Config, LoadedConfig};
    use crate::session::types::Session;
    use crate::session::worktree::MockWorktreeManager;
    use crate::state::store::StateStore;

    fn make_store() -> StateStore {
        let tmp = std::env::temp_dir().join(format!("maestro-test-{}.json", uuid::Uuid::new_v4()));
        StateStore::new(tmp)
    }

    fn make_worktree_mgr() -> Box<dyn crate::session::worktree::WorktreeManager + Send> {
        Box::new(MockWorktreeManager::new())
    }

    fn loaded(config: Config) -> LoadedConfig {
        LoadedConfig {
            config,
            path: std::path::PathBuf::from("test-maestro.toml"),
        }
    }

    fn minimal_config() -> Config {
        toml::from_str(
            r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            "#,
        )
        .unwrap()
    }

    fn config_with_sessions(extra: &str) -> Config {
        let toml_str = format!(
            r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            {}
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            "#,
            extra
        );
        toml::from_str(&toml_str).unwrap()
    }

    #[test]
    fn budget_enforcer_is_wired_from_config() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(app.budget_enforcer.is_some());
    }

    #[test]
    fn model_router_is_wired_from_config() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(app.model_router.is_some());
    }

    #[test]
    fn configure_sets_fork_policy() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(
            app.fork_policy.is_some(),
            "configure() must set fork_policy"
        );
    }

    #[test]
    fn config_is_stored_on_app() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(app.config.is_some());
    }

    #[test]
    fn plugin_runner_is_none_when_no_plugins() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(app.plugin_runner.is_none());
    }

    #[test]
    fn plugin_runner_is_some_when_plugins_configured() {
        let config: Config = toml::from_str(
            r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [[plugins]]
            name = "test-hook"
            on = "session_completed"
            run = "echo done"
            "#,
        )
        .unwrap();
        let app = setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), None);
        assert!(app.plugin_runner.is_some());
    }

    #[test]
    fn permission_mode_from_config_is_preserved() {
        let config = config_with_sessions(r#"permission_mode = "acceptEdits""#);
        let app = setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), None);
        assert_eq!(
            app.config.as_ref().unwrap().sessions.permission_mode,
            "acceptEdits"
        );
    }

    #[test]
    fn default_permission_mode_is_default_off() {
        // Bypass mode is opt-in (Settings toggle, --bypass-review CLI flag,
        // or explicit `permission_mode = "bypassPermissions"`). A minimal
        // config that doesn't set the field must NOT auto-enable bypass.
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert_eq!(
            app.config.as_ref().unwrap().sessions.permission_mode,
            "default"
        );
    }

    #[test]
    fn allowed_tools_from_config_are_preserved() {
        let config = config_with_sessions(r#"allowed_tools = ["Read", "Write"]"#);
        let app = setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), None);
        assert_eq!(
            app.config.as_ref().unwrap().sessions.allowed_tools,
            vec!["Read", "Write"]
        );
    }

    #[test]
    fn max_concurrent_override_takes_priority() {
        let config = config_with_sessions("max_concurrent = 5");
        let mut app =
            setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), Some(1));
        for i in 0..3 {
            app.pool.enqueue(Session::new(
                format!("prompt {i}"),
                "opus".into(),
                "orchestrator".into(),
                None,
                None,
            ));
        }
        app.pool.try_promote();
        assert_eq!(app.pool.active_count(), 1);
    }

    #[test]
    fn max_concurrent_from_config_when_no_override() {
        let config = config_with_sessions("max_concurrent = 2");
        let mut app =
            setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), None);
        for i in 0..3 {
            app.pool.enqueue(Session::new(
                format!("prompt {i}"),
                "opus".into(),
                "orchestrator".into(),
                None,
                None,
            ));
        }
        app.pool.try_promote();
        assert_eq!(app.pool.active_count(), 2);
    }

    #[test]
    fn dashboard_does_not_hardcode_permission_mode() {
        let config = config_with_sessions(r#"permission_mode = "plan""#);
        let app = setup_app_from_config(loaded(config), make_store(), make_worktree_mgr(), None);
        assert_eq!(
            app.config.as_ref().unwrap().sessions.permission_mode,
            "plan",
            "cmd_dashboard must not override permission_mode with a hardcoded value"
        );
    }

    #[test]
    fn app_once_mode_field_defaults_to_false() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(
            !app.once_mode,
            "App built from config must have once_mode = false"
        );
    }

    #[test]
    fn app_once_mode_field_is_settable() {
        let mut app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        app.once_mode = true;
        assert!(app.once_mode, "once_mode must be directly settable");
    }

    #[test]
    fn feature_flags_are_assignable_to_app() {
        let mut app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        let flags = crate::flags::store::FeatureFlags::new(
            std::collections::HashMap::new(),
            vec!["ci_auto_fix".to_string()],
            vec![],
        );
        app.flags = flags;
        assert!(
            app.flags.is_enabled(crate::flags::Flag::CiAutoFix),
            "app.flags must reflect assigned FeatureFlags"
        );
    }

    #[test]
    fn feature_flags_cli_disable_overrides_config_enable() {
        let mut config_entries = std::collections::HashMap::new();
        config_entries.insert("ci_auto_fix".to_string(), true);
        let flags = crate::flags::store::FeatureFlags::new(
            config_entries,
            vec![],
            vec!["ci_auto_fix".to_string()],
        );
        assert!(
            !flags.is_enabled(crate::flags::Flag::CiAutoFix),
            "CLI --disable-flag must override config enable"
        );
    }

    #[test]
    fn feature_flags_default_on_app_matches_flag_defaults() {
        let app = setup_app_from_config(
            loaded(minimal_config()),
            make_store(),
            make_worktree_mgr(),
            None,
        );
        assert!(
            app.flags.is_enabled(crate::flags::Flag::ContinuousMode),
            "ContinuousMode must default to true"
        );
        assert!(
            app.flags.is_enabled(crate::flags::Flag::AutoFork),
            "AutoFork must default to true"
        );
        assert!(
            !app.flags.is_enabled(crate::flags::Flag::CiAutoFix),
            "CiAutoFix must default to false"
        );
    }
}

#[cfg(test)]
mod workspace_trust_tests {
    use crate::commands::setup::setup_app_from_config_with_trust;
    use crate::config::{Config, LoadedConfig};
    use crate::session::worktree::MockWorktreeManager;
    use crate::state::store::StateStore;
    use std::path::Path;

    fn trust_app(workspace_trusted: bool) -> crate::tui::app::App {
        let config: Config = toml::from_str(
            r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            per_session_usd = 5.0
            total_usd = 50.0
            alert_threshold_pct = 80
            [notifications]
            [[sessions.completion_gates.commands]]
            name = "fmt"
            run = "echo gate-ok"
            "#,
        )
        .unwrap();
        setup_app_from_config_with_trust(
            LoadedConfig {
                config,
                path: std::path::PathBuf::from("maestro.toml"),
            },
            StateStore::new(
                std::env::temp_dir()
                    .join(format!("maestro-trust-test-{}.json", uuid::Uuid::new_v4())),
            ),
            Box::new(MockWorktreeManager::new()),
            None,
            false,
            workspace_trusted,
        )
    }

    #[test]
    fn workspace_trust_setup_marks_app_untrusted_and_wraps_gate_runner() {
        let app = trust_app(false);
        assert!(!app.workspace_trusted);
        let gate = crate::gates::types::CompletionGate::Command {
            name: "fmt".into(),
            command: "echo gate-ok".into(),
            required: true,
        };
        let results = app.gate_runner.run_gates(&[gate], Path::new("/tmp"));
        assert_eq!(results.len(), 1);
        assert!(!results[0].passed);
        assert!(results[0].message.contains("not trusted"));
    }

    #[test]
    fn workspace_trust_setup_keeps_trusted_gate_runner_executing() {
        let app = trust_app(true);
        assert!(app.workspace_trusted);
        let gate = crate::gates::types::CompletionGate::Command {
            name: "fmt".into(),
            command: "echo gate-ok".into(),
            required: true,
        };
        let results = app.gate_runner.run_gates(&[gate], Path::new("/tmp"));
        assert_eq!(results.len(), 1);
        assert!(results[0].passed, "message: {}", results[0].message);
    }
}
