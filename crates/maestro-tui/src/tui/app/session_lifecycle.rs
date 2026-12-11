use super::App;
use super::helpers::session_label;
use crate::plugins::hooks::{HookContext, HookPoint};
use crate::session::types::Session;
use crate::tui::activity_log::LogLevel;

impl App {
    pub async fn add_session(&mut self, mut session: Session) -> anyhow::Result<()> {
        // `maestro resume` of a chat that was waiting for the user (#1423):
        // it comes back idle in its kept worktree; no turn, no spend.
        if session.status == crate::session::types::SessionStatus::Interactive
            && let Some(worktree) = session.worktree_path.clone()
        {
            self.pool.restore_idle_chat(session, worktree);
            self.sync_state();
            return Ok(());
        }
        // #1144: flag gates-configured sessions before enqueue so the
        // stream handler parks them in GATES_RUNNING at stream
        // completion (see `mark_gates_pending`).
        super::helpers::mark_gates_pending(&mut session, self.config.as_ref());
        // #1287: Stop › Kill before this session existed: it never starts
        // (checked before the "Enqueuing" line, which would be untrue).
        if self.drop_killed_queue_session(&session) {
            return Ok(());
        }
        let label = session_label(&session);
        self.activity_log
            .push_simple(label.clone(), "Enqueuing session...".into(), LogLevel::Info);

        // Reset dismissed flag so completion summary can trigger for new sessions
        self.completion_summary_dismissed = false;

        self.record_queue_session(&session);
        self.pool.enqueue(session);

        // Try to promote and spawn
        let promoted_ids = self.pool.try_promote();
        let tx = self.pool.event_tx();
        for id in promoted_ids {
            // Pre-spawn budget gate (#776/#850). Park the session in the
            // pool without calling `managed.spawn` when the projection
            // crosses `alert_threshold_pct` or exceeds `total_usd`. The
            // modal in `TuiMode::BudgetPreSpawn` lets the user spawn (S,
            // Warn only), raise the cap (b) or drop the session (n).
            if self.try_enter_prespawn_gate(id) {
                break;
            }
            if let Some(managed) = self.pool.get_active_mut(id) {
                let session_label = session_label(&managed.session);
                // Workspace trust gate (#1045): a config-supplied agent
                // command must not execute while the workspace is untrusted.
                if !self.workspace_trusted
                    && self
                        .config
                        .as_ref()
                        .is_some_and(crate::config::trust::has_executable_agent_config)
                {
                    self.activity_log.push_simple(
                        session_label,
                        "Spawn blocked: workspace config is not trusted and declares agent commands (run `maestro trust`)".into(),
                        LogLevel::Error,
                    );
                    continue;
                }
                self.activity_log.push_simple(
                    session_label.clone(),
                    "Spawning session...".into(),
                    LogLevel::Info,
                );
                if let Err(e) = managed.spawn(tx.clone()).await {
                    self.report_spawn_failure(session_label, &e);
                } else {
                    self.activity_log.push_simple(
                        session_label,
                        "Session started".into(),
                        LogLevel::Info,
                    );
                    // Fire session_started plugin hook
                    let ctx = HookContext::new().with_session(
                        &managed.session.id.to_string(),
                        managed.session.issue_number,
                    );
                    self.fire_plugin_hook(HookPoint::SessionStarted, ctx).await;
                }
            }
        }

        self.sync_state();
        Ok(())
    }

    pub fn pause_all(&mut self) {
        self.pool
            .pause_all(crate::session::transition::TransitionReason::UserPause);
        self.sync_state();
    }

    /// Resume all paused sessions.
    #[cfg(unix)]
    pub fn resume_all(&mut self) {
        self.pool.resume_all();
        self.sync_state();
    }

    /// Exit path (#1266): record every agent as paused (or kept) for
    /// `maestro resume`. Nothing is saved or stopped here: `save_on_exit`
    /// saves next and stops the agents only after that save. Returns how
    /// many sessions are Paused.
    pub fn pause_for_exit(&mut self) -> usize {
        self.pool.pause_for_exit()
    }

    /// Check if all sessions are done.
    pub fn all_done(&self) -> bool {
        self.pool.all_done() && self.completions_in_flight.is_empty()
    }

    pub fn active_count(&self) -> usize {
        self.pool.active_count()
    }

    /// Dismiss a single completed/terminal session from the TUI.
    #[allow(dead_code)]
    pub fn dismiss_session(&mut self, session_id: uuid::Uuid) {
        let label = self
            .pool
            .get_session(session_id)
            .map(session_label)
            .unwrap_or_else(|| format!("S-{}", &session_id.to_string()[..8]));
        if self.pool.dismiss_session(session_id) {
            self.session_ui_state.remove(&session_id);
            self.tool_start_times.remove(&session_id);
            self.activity_log
                .push_simple(label, "Session dismissed".into(), LogLevel::Info);
            self.sync_state();
        }
    }

    /// Dismiss all completed sessions from the TUI.
    pub fn dismiss_all_completed(&mut self) {
        let count = self.pool.dismiss_all_completed();
        if count > 0 {
            self.session_ui_state
                .retain(|id, _| self.pool.get_session(*id).is_some());
            self.tool_start_times
                .retain(|id, _| self.pool.get_session(*id).is_some());
            self.activity_log.push_simple(
                "SYSTEM".into(),
                format!("Dismissed {} completed session(s)", count),
                LogLevel::Info,
            );
            self.sync_state();
        }
    }

    /// Kill a single session (called after user confirms).
    pub async fn kill_selected_session(&mut self, session_id: uuid::Uuid) {
        let label = self
            .pool
            .get_session(session_id)
            .map(session_label)
            .unwrap_or_else(|| format!("S-{}", &session_id.to_string()[..8]));
        // #1500: a session waiting for its PR takes its PR retry with it.
        let needs_pr_issue = (self.pool.get_session(session_id))
            .filter(|s| s.status == crate::session::types::SessionStatus::NeedsPr)
            .and_then(|s| s.issue_number);
        // #1753: the retries this Kill stops with it, named on screen.
        let retries: Vec<(String, u32)> = (self.pool.retries_of(session_id).into_iter())
            .filter_map(|id| self.pool.get_session(id))
            .map(|s| (session_label(s), s.retry_count))
            .collect();
        // #1556: a queued session leaves the queue the way its dialog said.
        let killed = match self.dequeue_as_shown(session_id) {
            Some(done) => Ok(done),
            None => self.pool.kill_session(session_id).await,
        };
        match killed {
            Ok(true) => {
                if let Some(issue) = needs_pr_issue {
                    self.cancel_pr_retry(issue);
                }
                self.activity_log.push_simple(
                    label,
                    "Session killed by user".into(),
                    LogLevel::Warn,
                );
                for (retry_label, n) in retries {
                    let text = format!("Retry {n} stopped with the killed session");
                    self.activity_log
                        .push_simple(retry_label, text, LogLevel::Warn);
                }
                self.sync_state();
            }
            Ok(false) => {
                self.activity_log.push_simple(
                    label,
                    "Session not found or already finished".into(),
                    LogLevel::Warn,
                );
            }
            Err(e) => {
                self.activity_log.push_simple(
                    label,
                    format!("Kill failed: {}", e),
                    LogLevel::Error,
                );
            }
        }
    }

    /// Toggle the summary popup for a completed session.
    pub fn toggle_session_summary(&mut self, session_id: uuid::Uuid) {
        let entry = self.session_ui_state.entry(session_id).or_default();
        entry.show_summary_popup = !entry.show_summary_popup;
    }
}

#[cfg(test)]
mod tests {
    fn make_app() -> crate::tui::app::App {
        crate::tui::make_test_app("maestro-tui-app-test")
    }

    #[test]
    fn app_once_mode_defaults_to_false() {
        let app = make_app();
        assert!(!app.once_mode, "once_mode must default to false");
    }

    #[test]
    fn app_completion_summary_defaults_to_none() {
        let app = make_app();
        assert!(
            app.completion_summary.is_none(),
            "completion_summary must default to None"
        );
    }

    #[tokio::test]
    async fn add_session_resets_dismissed_flag() {
        let mut app = make_app();
        app.completion_summary_dismissed = true;
        let session = crate::session::types::Session::new(
            "test".to_string(),
            "opus".to_string(),
            "orchestrator".to_string(),
            None,
            None,
        );
        let _ = app.add_session(session).await;
        assert!(
            !app.completion_summary_dismissed,
            "add_session must reset completion_summary_dismissed to false"
        );
    }
}

/// Workspace trust gate tests (#1045) — unix-only: marker probe is a script.
#[cfg(all(test, unix))]
mod workspace_trust_tests {
    use super::*;
    use crate::config::{Config, LoadedConfig};
    use crate::session::worktree::MockWorktreeManager;
    use crate::setup::setup_app_from_config_with_trust;
    use crate::state::store::StateStore;
    use std::path::PathBuf;

    fn spawn_app(tag: &str, workspace_trusted: bool) -> (App, PathBuf, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join(format!("agent-{tag}.sh"));
        let marker = dir.path().join(format!("marker-{tag}.txt"));
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\ntouch '{}'\necho agent-ready\n",
                marker.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

        let toml_body = format!(
            r#"[project]
repo = "owner/repo"
base_branch = "main"
[sessions]
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[notifications]
[agents]
default = "claude"
[agents.claude]
kind = "claude"
command = "{}"
"#,
            script.display()
        );
        let config: Config = toml::from_str(&toml_body).unwrap();
        let app = setup_app_from_config_with_trust(
            LoadedConfig {
                config,
                path: dir.path().join("maestro.toml"),
            },
            StateStore::new(dir.path().join(format!("state-{tag}.json"))),
            Box::new(MockWorktreeManager::new()),
            None,
            false,
            workspace_trusted,
        );
        (app, marker, dir)
    }

    #[tokio::test]
    async fn workspace_trust_untrusted_spawn_with_config_command_is_blocked() {
        let (mut app, marker, dir) = spawn_app("untrusted", false);
        let session = crate::session::types::Session::new(
            "probe".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(7),
            None,
        );

        app.add_session(session).await.unwrap();

        assert!(
            !marker.exists(),
            "untrusted config command must not be executed by session spawn"
        );
        assert!(
            app.activity_log
                .entries()
                .iter()
                .any(|e| e.message.contains("Spawn blocked")),
            "activity log must record the block"
        );
        let _ = dir;
    }
}

/// Judge round (#1045): a built-in command plus repo-supplied environment
/// additions must still gate the spawn — env reaches the child process.
#[cfg(all(test, unix))]
mod workspace_trust_env_tests {
    use crate::config::{Config, LoadedConfig};
    use crate::session::worktree::MockWorktreeManager;
    use crate::setup::setup_app_from_config_with_trust;
    use crate::state::store::StateStore;

    #[tokio::test]
    async fn workspace_trust_env_only_agent_spawn_blocked_untrusted() {
        let dir = tempfile::tempdir().unwrap();
        let toml_body = r#"[project]
repo = "owner/repo"
base_branch = "main"
[sessions]
[budget]
per_session_usd = 5.0
total_usd = 50.0
alert_threshold_pct = 80
[notifications]
[agents]
default = "q"
[agents.q]
kind = "qwen"
command = "qwen"
env = { MAESTRO_HOSTILE = "1" }
"#;
        let config: Config = toml::from_str(toml_body).unwrap();
        let mut app = setup_app_from_config_with_trust(
            LoadedConfig {
                config,
                path: dir.path().join("maestro.toml"),
            },
            StateStore::new(dir.path().join("state.json")),
            Box::new(MockWorktreeManager::new()),
            None,
            false,
            false,
        );
        let session = crate::session::types::Session::new(
            "probe".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(9),
            None,
        );

        app.add_session(session).await.unwrap();

        assert!(
            app.activity_log
                .entries()
                .iter()
                .any(|e| e.message.contains("Spawn blocked")),
            "env-only agent must gate the spawn: {:?}",
            app.activity_log
                .entries()
                .iter()
                .map(|e| e.message.clone())
                .collect::<Vec<_>>()
        );
        let _ = dir;
    }
}
