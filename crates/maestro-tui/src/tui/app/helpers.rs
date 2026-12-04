use crate::config::Config;
use crate::gates::types::CompletionGate;
use crate::session::types::Session;
use crate::tui::screens::{PromptInputScreen, PromptSessionConfig};

/// Open Run prompt with the history and `[behavior.launch]` defaults. The
/// draft kept on `Esc` (#1271) is taken and restored, with a status line
/// that says so.
pub(crate) fn create_prompt_input_screen(app: &mut crate::tui::app::App) -> PromptInputScreen {
    let launch_defaults = app
        .config
        .as_ref()
        .map(|c| c.launch_defaults())
        .unwrap_or((true, false));
    let draft = std::mem::take(&mut app.prompt_draft);
    let mut screen = PromptInputScreen::new().with_launch_defaults(launch_defaults);
    let prompts: Vec<String> = app
        .prompt_history
        .entries()
        .iter()
        .map(|e| e.prompt.clone())
        .collect();
    screen.set_history(prompts);
    if !draft.is_empty() {
        screen.set_editor_text(&draft);
        screen.refresh_detected_refs();
        screen.status_message = Some("Draft restored".to_string());
    }
    screen
}

/// The whole `TuiCommand::LaunchPromptSession` arm (#1271): build the
/// session, record the prompt in history, queue the spawn.
pub(crate) fn launch_prompt_session(app: &mut crate::tui::app::App, config: PromptSessionConfig) {
    let original_prompt = config.prompt.clone();
    let session = build_prompt_session(app, config);
    app.prompt_history
        .push(crate::state::prompt_history::PromptHistoryEntry {
            prompt: original_prompt,
            timestamp: chrono::Utc::now(),
            session_id: Some(session.id),
            outcome: crate::state::prompt_history::PromptOutcome::Unknown,
        });
    app.pending_session_launches.push(session);
}

/// The session a Run prompt launch starts: the agent's model, the default
/// agent mode (orchestrator / vibe), the launch Mode chosen in Run settings
/// (#1662), and the attached images as image paths (#1271), so the pool
/// copies them into the worktree.
fn build_prompt_session(app: &crate::tui::app::App, config: PromptSessionConfig) -> Session {
    let agent_id = config
        .agent_id
        .clone()
        .unwrap_or_else(|| app.selected_agent_id());
    let model = app
        .config
        .as_ref()
        .and_then(|c| c.resolve_agent(Some(&agent_id)).ok())
        .and_then(|resolved| resolved.config.model)
        .unwrap_or_else(|| app.session_config.default_model.clone());
    let mode = app.session_config.default_mode.clone();
    let mode_config = crate::modes::resolve_session_mode_config(&mode, app.config.as_ref());
    let images = config
        .image_paths
        .iter()
        .map(std::path::PathBuf::from)
        .collect();
    let session = Session::new(config.prompt, model, mode, None, None)
        .with_mode_config(mode_config)
        .with_agent_id(Some(agent_id))
        .with_image_paths(images);
    with_launch_flags(session, (config.produce_pr, config.interaction))
}

/// Apply the launch dialog's Mode, as `LaunchMode::flags()` gives it
/// (`(produce_pr, interaction)`), to a session about to be queued (#1662).
pub(crate) fn with_launch_flags(
    mut session: Session,
    (produce_pr, interaction): (bool, bool),
) -> Session {
    session.produce_pr = produce_pr;
    session.session_mode = crate::session::types::SessionMode::from(interaction);
    session
}

pub(crate) fn session_label(session: &Session) -> String {
    match session.issue_number {
        Some(n) => format!("#{}", n),
        None => format!("S-{}", &session.id.to_string()[..8]),
    }
}

/// Build the completion-gate list from a config, used by both the
/// in-pipeline gate run (`completion_pipeline.rs`) and the `[g]` retry
/// path (`gate_retry.rs`). Single source of truth so the two callers
/// can't drift on which gates run.
pub(crate) fn build_completion_gates(config: Option<&Config>) -> Vec<CompletionGate> {
    if let Some(cfg) = config
        && cfg.sessions.completion_gates.enabled
        && !cfg.sessions.completion_gates.commands.is_empty()
    {
        return cfg
            .sessions
            .completion_gates
            .commands
            .iter()
            .map(CompletionGate::from_config_entry)
            .collect();
    }
    if let Some(cfg) = config
        && cfg.gates.enabled
    {
        return vec![CompletionGate::TestsPass {
            command: cfg.gates.test_command.clone(),
        }];
    }
    Vec::new()
}

pub(super) fn build_gate_fix_prompt(issue_number: u64, failure_details: &str) -> String {
    format!(
        "Fix the gate failures for issue #{issue_number}.\n\n\
         GATE FAILURES:\n{failure_details}\n\n\
         IMPORTANT: You are running in unattended mode. \
         Do NOT use AskUserQuestion. \
         Read the failing code, fix the issues, then commit and push. \
         Run the failing gate commands locally to reproduce, then fix and verify. \
         Keep the fix minimal — do NOT refactor unrelated code. Only fix the gate failures."
    )
}

/// #1144: flag sessions that will run completion gates, so the stream
/// handler parks them in `GATES_RUNNING` at stream completion instead
/// of settling `COMPLETED` before the pipeline runs the gates. Single
/// source of truth for the flag, derived from the same config the
/// completion pipeline reads (`build_completion_gates`).
///
/// The flag means "gates are configured for this session" — the
/// writer checks config + issue number only. The reader (the stream
/// handler) additionally requires a worktree and a non-Interactive
/// session mode before parking, because Interactive sessions never
/// enter the completion pipeline and the gate block needs a worktree.
pub(crate) fn mark_gates_pending(session: &mut Session, config: Option<&Config>) {
    session.gates_pending =
        session.issue_number.is_some() && !build_completion_gates(config).is_empty();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gated_config() -> Option<Config> {
        let toml = "[project]\nrepo = \"owner/repo\"\n\
                    [sessions]\n\
                    [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
                    [github]\n[notifications]\n\
                    [gates]\nenabled = true\ntest_command = \"true\"\n";
        Some(toml::from_str(toml).expect("test config parse"))
    }

    #[test]
    fn marks_gated_issue_sessions() {
        let mut s = Session::new(
            "work".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(1144),
            None,
        );
        mark_gates_pending(&mut s, gated_config().as_ref());
        assert!(s.gates_pending, "issue session with gates must be flagged");
    }

    #[test]
    fn does_not_mark_without_gates() {
        let mut s = Session::new(
            "work".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(1144),
            None,
        );
        mark_gates_pending(&mut s, None);
        assert!(
            !s.gates_pending,
            "no config → no gates → session must not be flagged"
        );
    }

    #[test]
    fn does_not_mark_sessions_without_issue() {
        let mut s = Session::new(
            "chat".into(),
            "opus".into(),
            "orchestrator".into(),
            None,
            None,
        );
        mark_gates_pending(&mut s, gated_config().as_ref());
        assert!(
            !s.gates_pending,
            "sessions without an issue never enter the completion pipeline — must not be flagged"
        );
    }
}
