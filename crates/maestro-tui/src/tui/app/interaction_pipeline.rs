//! Interactive turns through the normal session pipeline (#947/#948).
//!
//! Phases 2+3 of the unified-interactive-sessions design (spec
//! `docs/superpowers/specs/2026-06-04-unified-interactive-sessions-design.md`
//! §4.1, §4.3, §6): an interaction IS a `SessionMode::Interactive`
//! [`crate::session::types::Session`] in the pool — same prompt path,
//! provider routing, and telemetry funnel (`ManagedSession::handle_event`)
//! as a one-shot turn. The first turn is a normal `spawn` (the issue work,
//! narrated in chat); follow-ups go through `send_followup_turn`
//! (`--resume <agent_session_id>`). When a turn would settle on a one-shot
//! terminal status, the `Session::transition_to` interception keeps the
//! session alive (`SessionStatus::Interactive` + `settled_from`).
//!
//! The Interaction screen stays a [`TurnEvent`] consumer: this module
//! derives chat `TurnEvent`s from the session's `StreamEvent`s and applies
//! them through the existing `TuiDataEvent::InteractionTurnEvent` arm. The
//! transcript persists on `Session::turns`; turn activity lives on
//! `Session::turn_state`.

use chrono::Utc;
use uuid::Uuid;

use super::App;
use crate::session::interaction::{TurnEvent, TurnRecord, TurnRole, TurnState};
use crate::session::manager::SESSION_RUN_ENDED_CODE;
use crate::session::types::{SessionMode, SessionStatus, StreamEvent};
use crate::tui::activity_log::LogLevel;

impl App {
    /// Dispatch one interaction turn through the normal pipeline. First
    /// turn for the issue (session still `Queued`) → seed the prompt and
    /// `spawn`. Later turns → `send_followup_turn` on the bound
    /// conversation.
    pub(crate) async fn dispatch_interaction_turn(
        &mut self,
        issue_number: u64,
        prompt: String,
        model: String,
    ) {
        let mode = self.interaction_mode_label(issue_number);
        // Re-resolve the model from the session's selected agent (#929):
        // the launch-time value is the global default, wrong for a
        // non-Claude provider.
        let model = self.interaction_turn_model(issue_number, model);

        let now = Utc::now();
        let Some(managed) = self.pool.interactive_managed_mut(issue_number) else {
            tracing::warn!("SendInteractionTurn for #{issue_number} with no live interaction");
            return;
        };
        // Mirror the turn into the persisted transcript; the screen keeps
        // its own copy via the TurnStarted event below.
        managed.session.turns.push(TurnRecord {
            role: TurnRole::User,
            content: prompt.clone(),
            started_at: now,
            finished_at: Some(now),
            tools: Vec::new(),
            cost_usd: None,
        });
        managed.session.turns.push(TurnRecord {
            role: TurnRole::Agent,
            content: String::new(),
            started_at: now,
            finished_at: None,
            tools: Vec::new(),
            cost_usd: None,
        });
        managed.session.turn_state = TurnState::Streaming;

        // First turn = the session has never spawned: it carries the built
        // issue prompt (#946) and re-resolves model/mode now that the issue
        // cache is warm (the launch-time values were defaults, #953).
        let first_turn = managed.session.status == SessionStatus::Queued;
        if first_turn {
            managed.session.prompt = prompt.clone();
            managed.session.model = model;
            managed.session.mode = mode;
        }
        let id = managed.session.id;

        self.apply_interaction_turn_event(
            issue_number,
            TurnEvent::TurnStarted {
                role: TurnRole::Agent,
                at: now,
            },
        );

        let tx = self.pool.event_tx();
        // Workspace trust gate (#1045): interaction sessions spawn through
        // this funnel without ever passing `add_session`, so both the first
        // turn (spawn) and follow-ups consult the gate here.
        if !self.workspace_trusted
            && self
                .config
                .as_ref()
                .is_some_and(crate::config::trust::has_executable_agent_config)
        {
            // #1482: while the chat for this issue is open, the block already
            // surfaces once as the screen's "turn failed" WARN (plus the
            // System turn) via fail_interaction_turn — same rule as #1470.
            // Push the ERR only when no chat would take that WARN, so one
            // block is never two alerts, and never zero.
            let chat_open = (self.screen_state.interaction_screen.as_ref())
                .is_some_and(|screen| screen.is_for_issue(issue_number));
            if !chat_open {
                self.activity_log.push_simple(
                    format!("#{issue_number}"),
                    "Interaction blocked: workspace config is not trusted and declares agent commands (run `maestro trust`)".into(),
                    LogLevel::Error,
                );
            }
            self.fail_interaction_turn(
                issue_number,
                "blocked: workspace config is not trusted (run `maestro trust`)".to_string(),
            );
            return;
        }
        // #1243 "every spawn": the first turn passes the pre-spawn budget
        // gate like the queue paths (it also notes a bypass spawn, #1411).
        // Parked: the gate modal resumes (`y`/`s`) or cancels (`n`) it.
        if first_turn && self.try_enter_prespawn_gate(id) {
            return;
        }
        let result = match self.pool.get_active_mut(id) {
            Some(managed) if first_turn => managed.spawn(tx).await,
            Some(managed) => managed.send_followup_turn(prompt, tx),
            None => return,
        };
        if let Err(e) = result {
            self.fail_interaction_turn(issue_number, format!("failed to start turn: {e}"));
        }
    }

    /// Derive chat [`TurnEvent`]s from an Interactive-mode session's stream
    /// (#947). Called from `handle_session_event` after the standard
    /// per-session machinery ran; a no-op for one-shot sessions.
    pub(crate) fn forward_interactive_stream_event(
        &mut self,
        session_id: Uuid,
        event: &StreamEvent,
    ) {
        let Some(managed) = self.pool.get_active_mut(session_id) else {
            return;
        };
        if managed.session.session_mode != SessionMode::Interactive {
            return;
        }
        let Some(issue_number) = managed.session.issue_number else {
            return;
        };

        let mut queued = None;
        let turn_event = match event {
            StreamEvent::AssistantMessage { text } => {
                if let Some(turn) = streaming_agent_turn(&mut managed.session.turns) {
                    turn.content.push_str(text);
                }
                Some(TurnEvent::Chunk(text.clone()))
            }
            // #1293: tool calls show in the chat, one row each.
            StreamEvent::ToolUse { .. } | StreamEvent::ToolResult { .. } => {
                super::interaction_turn_fold::fold_tool_event(&mut managed.session.turns, event);
                None
            }
            StreamEvent::Completed { cost_usd } => {
                let at = Utc::now();
                if let Some(turn) = streaming_agent_turn(&mut managed.session.turns) {
                    turn.finished_at = Some(at);
                    turn.cost_usd = super::interaction_turn_fold::reported_cost(*cost_usd);
                }
                Some(TurnEvent::TurnFinished { at }) // still Streaming: see `end_run`
            }
            StreamEvent::Warning { code, .. } if code == SESSION_RUN_ENDED_CODE => {
                queued = super::interaction_turn_fold::end_run(&mut managed.session);
                None
            }
            StreamEvent::Error { message } => {
                let at = Utc::now();
                if let Some(turn) = streaming_agent_turn(&mut managed.session.turns) {
                    turn.finished_at = Some(at);
                }
                managed.session.turns.push(TurnRecord {
                    role: TurnRole::System,
                    content: message.clone(),
                    started_at: at,
                    finished_at: Some(at),
                    tools: Vec::new(),
                    cost_usd: None,
                });
                managed.session.turn_state = TurnState::Idle;
                Some(TurnEvent::Error(message.clone()))
            }
            _ => None,
        };
        // A /pushup announcement deferred mid-stream posts now that the
        // streamed output is preserved (#936 contract, #949 semantics).
        let deferred_pr = managed.settle_queued_pr_notice();

        if let Some(event) = turn_event {
            self.apply_interaction_turn_event(issue_number, event);
        }
        if let Some(pr_number) = deferred_pr {
            self.apply_pr_linked_announcement(issue_number, pr_number);
        }
        if let Some(prompt) = queued {
            self.send_queued_turn(issue_number, prompt);
        }
    }

    /// Post the "PR #N created" announcement (#949, spec §4.4): a `System`
    /// turn on the persisted transcript, the same turn on the open screen
    /// (which stays open), and the activity-log line. Shared by the marker
    /// path (idle turn) and the deferred settle path (#936).
    pub(crate) fn apply_pr_linked_announcement(&mut self, issue_number: u64, pr_number: u64) {
        let at = Utc::now();
        if let Some(managed) = self.pool.interactive_managed_mut(issue_number) {
            managed.session.turns.push(TurnRecord {
                role: TurnRole::System,
                content: format!("PR #{pr_number} created — session stays open (Ctrl+W to quit)"),
                started_at: at,
                finished_at: Some(at),
                tools: Vec::new(),
                cost_usd: None,
            });
        }
        let action = self
            .screen_state
            .interaction_screen
            .as_mut()
            .filter(|screen| screen.is_for_issue(issue_number))
            .map(|screen| screen.on_pr_linked(pr_number));
        match action {
            Some(crate::tui::screens::ScreenAction::LogActivity {
                tag,
                message,
                level,
            }) => self.activity_log.push_simple(tag, message, level),
            _ => {
                // Screen closed or on another issue: still log the line so
                // the outcome is not silently dropped.
                self.activity_log.emit_interaction(
                    &crate::work::activity::InteractionActivity::PrLinked {
                        issue: issue_number,
                        pr_number,
                    },
                );
            }
        }
    }

    /// Settle a turn that never started (dispatch failure): close the
    /// streaming records, surface a `System` note, unlock the input.
    fn fail_interaction_turn(&mut self, issue_number: u64, message: String) {
        let at = Utc::now();
        if let Some(managed) = self.pool.interactive_managed_mut(issue_number) {
            if let Some(turn) = streaming_agent_turn(&mut managed.session.turns) {
                turn.finished_at = Some(at);
            }
            managed.session.turns.push(TurnRecord {
                role: TurnRole::System,
                content: message.clone(),
                started_at: at,
                finished_at: Some(at),
                tools: Vec::new(),
                cost_usd: None,
            });
            managed.session.turn_state = TurnState::Idle;
        }
        self.apply_interaction_turn_event(issue_number, TurnEvent::Error(message));
    }

    /// Apply a derived [`TurnEvent`] through the existing data-event arm so
    /// screen application + activity logging + deferred-teardown handling
    /// stay in one place.
    fn apply_interaction_turn_event(&mut self, issue_number: u64, event: TurnEvent) {
        self.handle_data_event(crate::tui::app::TuiDataEvent::InteractionTurnEvent {
            issue_number,
            event,
        });
    }

    /// Agent-mode label for the pipeline session: resolved from the cached
    /// issue's labels like a one-shot launch, falling back to the
    /// configured default when the cache is cold.
    fn interaction_mode_label(&self, issue_number: u64) -> String {
        self.state
            .issue_cache
            .get(&issue_number)
            .map(|issue| issue.labels.clone())
            .map(|labels| {
                self.resolve_model_and_mode(&labels, Some(&self.selected_agent_id()))
                    .1
            })
            .unwrap_or_else(|| self.session_config.default_mode.clone())
    }

    /// Per-agent model for the pipeline session's first turn (#929).
    /// Resolved from the session's selected agent like a one-shot launch:
    /// the launch-time value is the global default, but opencode/qwen need
    /// their OWN configured model — handing a non-Claude provider Claude's
    /// `opus` produces `Model not found: opus/.`. Falls back to `fallback`
    /// (the passed launch model) when the session is gone or the cache is
    /// cold; `resolve_model_and_mode` itself falls back to the default
    /// model when the agent declares none, so the Claude path is unchanged.
    fn interaction_turn_model(&self, issue_number: u64, fallback: String) -> String {
        let Some(managed) = self.pool.interactive_managed(issue_number) else {
            return fallback;
        };
        let agent_id = managed.session.agent_id.clone();
        let labels = self
            .state
            .issue_cache
            .get(&issue_number)
            .map(|issue| issue.labels.clone())
            .unwrap_or_default();
        self.resolve_model_and_mode(&labels, agent_id.as_deref()).0
    }
}

/// The in-flight agent record (last `Agent` turn not yet finished).
pub(super) fn streaming_agent_turn(turns: &mut [TurnRecord]) -> Option<&mut TurnRecord> {
    turns
        .last_mut()
        .filter(|t| t.role == TurnRole::Agent && t.finished_at.is_none())
}

/// Workspace trust gate tests (#1045) — judge round: interactive chat
/// sessions spawn through dispatch_interaction_turn, which must respect
/// the gate.
#[cfg(all(test, unix))]
mod workspace_trust_tests {
    use crate::config::{Config, LoadedConfig};
    use crate::session::worktree::MockWorktreeManager;
    use crate::setup::setup_app_from_config_with_trust;
    use crate::state::store::StateStore;

    #[tokio::test]
    async fn workspace_trust_interaction_turn_blocked_untrusted() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agent.sh");
        let marker = dir.path().join("marker.txt");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\necho ready\n", marker.display()),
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
        app.pool
            .create_interaction_session(42, false, "opus".into(), "orchestrator".into(), None);

        app.dispatch_interaction_turn(42, "hello".into(), "opus".into())
            .await;

        assert!(
            !marker.exists(),
            "interaction first turn must not spawn an untrusted config command"
        );
        assert!(
            app.activity_log
                .entries()
                .iter()
                .any(|e| e.message.contains("not trusted")),
            "block must be visible in the activity log"
        );
        let _ = dir;
    }
}
