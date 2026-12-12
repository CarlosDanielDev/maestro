//! #1470: one failure raises exactly one alert. While the chat for an
//! interaction is open, its error shows as the screen's "turn failed" WARN
//! (plus a System turn); with no chat open for that issue (Esc'd, in the
//! background, or another issue on screen) it keeps the session ERR. Never
//! two, never zero.

use crate::agent_provider::test_fakes::{ScriptedEnd, ScriptedProvider, ScriptedTurn};
use crate::session::interaction::TurnRole;
use crate::session::types::{Session, SessionStatus};
use crate::tui::activity_log::{LogEntry, LogLevel};
use crate::tui::app::App;
use crate::tui::app::interaction_pipeline_tests::{
    app_with_interaction, pump_session_events, scripted_turn,
};
use crate::tui::input_handler::handle_key;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

const SPAWN_FAIL: &str = "scripted spawn failure";

fn spawn_fail() -> ScriptedTurn {
    ScriptedTurn {
        events: vec![],
        end: ScriptedEnd::SpawnFail,
    }
}

/// Alerts about the failure only: the launch also raises an unrelated
/// bypass-mode notice.
fn failure_alerts(app: &mut App, needle: &str) -> Vec<LogEntry> {
    let alerts = app.activity_log.take_alerts();
    (alerts.into_iter())
        .filter(|e| e.message.contains(needle))
        .collect()
}

/// Leave the chat the way a user does: `Esc` through `handle_key` on a
/// drawn terminal (≥ 80x24, so the size guard does not eat the key).
async fn leave_chat(app: &mut App) {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    handle_key(app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)).await;
    assert!(
        app.screen_state.interaction_screen.is_none(),
        "setup: Esc closes the chat; mode {:?}",
        app.tui_mode
    );
}

/// Chat open for the session: one alert (the WARN "turn failed", which
/// names the cause) and one System turn, not an extra ERR.
#[tokio::test]
async fn failed_first_turn_raises_one_alert() {
    let (mut app, _provider) = app_with_interaction("one-alert-1470", 1470, vec![spawn_fail()]);

    app.dispatch_interaction_turn(1470, "do the work".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;

    let failure = failure_alerts(&mut app, SPAWN_FAIL);
    assert_eq!(failure.len(), 1, "one failure, one alert: {failure:?}");
    assert!(
        failure[0].message.contains("#1470 turn failed"),
        "the one alert must say what failed: {failure:?}"
    );
    let managed = app.pool.interactive_managed(1470).expect("interaction");
    let system_turns = (managed.session.turns.iter())
        .filter(|t| t.role == TurnRole::System)
        .count();
    assert_eq!(system_turns, 1, "one System turn in the chat");
}

/// The first-turn spawn handshake is non-blocking (#803): the failure can
/// land after the user left the chat. It must still raise one alert.
#[tokio::test]
async fn background_first_turn_failure_raises_one_alert() {
    let (mut app, _provider) = app_with_interaction("bg-first-1470", 1470, vec![spawn_fail()]);

    app.dispatch_interaction_turn(1470, "do the work".into(), "opus".into())
        .await;
    leave_chat(&mut app).await;
    pump_session_events(&mut app).await;

    let failure = failure_alerts(&mut app, SPAWN_FAIL);
    assert_eq!(failure.len(), 1, "never silent, never two: {failure:?}");
    assert_eq!(failure[0].level, LogLevel::Error, "{failure:?}");
    assert_eq!(failure[0].session_label, "#1470", "{failure:?}");
}

/// A follow-up turn that fails after the user left the chat raises one
/// alert.
#[tokio::test]
async fn background_followup_failure_raises_one_alert() {
    let followup_fail = ScriptedTurn {
        events: vec![],
        end: ScriptedEnd::FailedStatus {
            status: "1",
            stderr: "scripted follow-up failure",
        },
    };
    let (mut app, _provider) = app_with_interaction(
        "bg-followup-1470",
        1470,
        vec![scripted_turn("hi", "conv-1470"), followup_fail],
    );
    app.dispatch_interaction_turn(1470, "do the work".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;
    let _ = app.activity_log.take_alerts();

    app.dispatch_interaction_turn(1470, "and more".into(), "opus".into())
        .await;
    leave_chat(&mut app).await;
    pump_session_events(&mut app).await;

    let failure = failure_alerts(&mut app, "scripted follow-up failure");
    assert_eq!(failure.len(), 1, "never silent, never two: {failure:?}");
    assert_eq!(failure[0].level, LogLevel::Error, "{failure:?}");
}

/// Chat open for #1470, #1471 fails in the background: one alert, and it
/// names #1471. The #1470 screen does not take #1471's event.
#[tokio::test]
async fn other_issue_failure_names_its_own_issue() {
    let (mut app, _provider) = app_with_interaction("other-1470", 1470, vec![spawn_fail()]);
    app.pool
        .create_interaction_session(
            1471,
            false,
            "opus".to_string(),
            "orchestrator".to_string(),
            None,
        )
        .expect("worktree created");

    app.dispatch_interaction_turn(1471, "do the work".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;

    let failure = failure_alerts(&mut app, SPAWN_FAIL);
    assert_eq!(failure.len(), 1, "one failure, one alert: {failure:?}");
    let text = format!("{} {}", failure[0].session_label, failure[0].message);
    assert!(
        text.contains("#1471") && !text.contains("#1470"),
        "the alert must name #1471: {failure:?}"
    );
    let screen = app.screen_state.interaction_screen.as_ref().unwrap();
    assert!(screen.is_for_issue(1470), "setup: #1470 stays on screen");
}

/// A one-shot session whose provider fails to start keeps its ERR alert,
/// exactly one.
#[tokio::test]
async fn non_interaction_spawn_failure_still_alerts() {
    let mut app = crate::tui::make_test_app("one-shot-fail-1470");
    let provider = ScriptedProvider::new(vec![spawn_fail()]);
    app.pool.set_provider(std::sync::Arc::new(provider));
    let session = Session::new(
        "probe".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(1470),
        None,
    );
    let id = session.id;

    app.add_session(session).await.unwrap();
    pump_session_events(&mut app).await;

    let status = app.pool.get_session(id).map(|s| s.status);
    assert_eq!(status, Some(SessionStatus::Errored), "setup: spawn failed");
    let failure = failure_alerts(&mut app, SPAWN_FAIL);
    assert_eq!(failure.len(), 1, "one failure, one alert: {failure:?}");
    assert_eq!(failure[0].level, LogLevel::Error, "{failure:?}");
}

/// An app whose workspace is untrusted and whose config declares an
/// executable agent command — the exact two inputs the trust gate (#1045)
/// consults before any interaction turn spawns. The `_dir` TempDir must stay
/// bound for the whole test: the app's state store lives inside it.
#[cfg(unix)]
fn untrusted_trust_app(tag: &str) -> (App, tempfile::TempDir) {
    use crate::config::{Config, LoadedConfig};
    use crate::session::worktree::MockWorktreeManager;
    use crate::setup::setup_app_from_config_with_trust;
    use crate::state::store::StateStore;

    let dir = tempfile::tempdir().unwrap();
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
command = "/usr/local/bin/agent-{tag}"
"#,
    );
    let config: Config = toml::from_str(&toml_body).unwrap();
    let app = setup_app_from_config_with_trust(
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
    (app, dir)
}

/// #1482: a trust-blocked turn with the chat open raises exactly one alert
/// naming `maestro trust` (the screen's "turn failed" WARN) and one System
/// turn — never also the background ERR. The send goes through `handle_key`
/// (drawn terminal ≥ 80x24 so the size guard lets the keys through).
#[cfg(unix)]
#[tokio::test]
async fn trust_blocked_turn_raises_one_alert() {
    let (mut app, _dir) = untrusted_trust_app("chat-1482");
    app.pool
        .create_interaction_session(1482, false, "opus".into(), "orchestrator".into(), None)
        .expect("worktree created");
    let managed = app
        .pool
        .interactive_managed(1482)
        .expect("interaction just created");
    app.screen_state.interaction_screen =
        Some(crate::tui::screens::InteractionScreen::for_managed(managed));
    app.tui_mode = crate::tui::app::TuiMode::Interaction;

    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|f| crate::tui::ui::draw(f, &mut app))
        .unwrap();
    for c in "hi".chars() {
        handle_key(
            &mut app,
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
        )
        .await;
    }
    handle_key(&mut app, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)).await;

    // The main loop executes the queued send directly (#947).
    let commands = std::mem::take(&mut app.pending_commands);
    assert_eq!(commands.len(), 1, "setup: Enter queued exactly the send");
    for cmd in commands {
        if let crate::tui::app::TuiCommand::SendInteractionTurn {
            issue_number,
            prompt,
            model,
        } = cmd
        {
            app.dispatch_interaction_turn(issue_number, prompt, model)
                .await;
        }
    }

    let alerts = app.activity_log.take_alerts();
    assert_eq!(alerts.len(), 1, "one block, one alert: {alerts:?}");
    assert!(
        alerts[0].message.contains("maestro trust"),
        "the one alert must say what to do: {alerts:?}"
    );
    assert_eq!(alerts[0].level, LogLevel::Warn, "{alerts:?}");
    let managed = app
        .pool
        .interactive_managed(1482)
        .expect("interaction stays alive");
    let system_turns = (managed.session.turns.iter())
        .filter(|t| t.role == TurnRole::System)
        .count();
    assert_eq!(system_turns, 1, "one System turn in the chat");
}

/// #1482: a trust-blocked turn with no chat open still raises exactly one
/// alert (never zero) — the background ERR.
#[cfg(unix)]
#[tokio::test]
async fn trust_blocked_background_turn_raises_one_alert() {
    let (mut app, _dir) = untrusted_trust_app("bg-1482");
    app.pool
        .create_interaction_session(1482, false, "opus".into(), "orchestrator".into(), None)
        .expect("worktree created");

    app.dispatch_interaction_turn(1482, "do the work".into(), "opus".into())
        .await;

    let alerts = app.activity_log.take_alerts();
    assert_eq!(alerts.len(), 1, "never silent, never two: {alerts:?}");
    assert!(
        alerts[0].message.contains("maestro trust"),
        "the one alert must say what to do: {alerts:?}"
    );
    assert_eq!(alerts[0].level, LogLevel::Error, "{alerts:?}");
}
