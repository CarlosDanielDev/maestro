//! #1293 judge round 2: the turn and the provider run are two states. The
//! turn goes Idle on `Completed` (the screen is free), while the queued
//! message waits for the run to end. Split from `interaction_turn_tests.rs`
//! (file-size budget); reuses the pipeline's scripted-provider helpers.

#![cfg(test)]

use super::interaction_pipeline_tests::{app_with_interaction, pump_session_events};
use crate::agent_provider::test_fakes::{ScriptedEnd, ScriptedTurn};
use crate::session::interaction::TurnState;
use crate::session::types::StreamEvent;
use crate::tui::app::{App, TuiCommand};
use crate::tui::navigation::InputMode;
use crate::tui::screens::test_helpers::{key_event, key_event_with_modifiers};
use crate::tui::screens::{InteractionScreen, InteractionView, Screen};
use crossterm::event::{KeyCode, KeyModifiers};

fn refresh_view(app: &mut App, issue: u64) {
    let session = &app.pool.interactive_managed(issue).unwrap().session;
    let view = InteractionView::from_session(session);
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    screen.set_view(view);
}

/// Press a key and run its action; returns the action's Debug text.
fn press(app: &mut App, event: crossterm::event::Event) -> String {
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    let action = screen.handle_input(&event, InputMode::Insert);
    let text = format!("{action:?}");
    crate::tui::screen_dispatch::handle_screen_action(app, action);
    text
}

fn queue_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, key_event(KeyCode::Char(c)));
    }
    press(app, key_event(KeyCode::Enter));
}

fn sent_turns(app: &App) -> Vec<String> {
    app.pending_commands
        .iter()
        .filter_map(|c| match c {
            TuiCommand::SendInteractionTurn { prompt, .. } => Some(prompt.clone()),
            _ => None,
        })
        .collect()
}

fn drawn(app: &mut App) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    let theme = crate::tui::theme::Theme::dark();
    let mut terminal = Terminal::new(TestBackend::new(110, 30)).unwrap();
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    format!("{:?}", terminal.backend())
}

fn turn(events: Vec<StreamEvent>, end: ScriptedEnd) -> ScriptedTurn {
    ScriptedTurn { events, end }
}

fn ok_end() -> ScriptedEnd {
    ScriptedEnd::Ok {
        exit_code: Some(0),
        session_id: Some("conv-1293"),
    }
}

fn reply() -> StreamEvent {
    StreamEvent::AssistantMessage {
        text: "done".into(),
    }
}

fn completed() -> StreamEvent {
    StreamEvent::Completed { cost_usd: 0.05 }
}

/// The agent's result line came (`Completed`) but its process never exits
/// (a background child holds it, #1139): the turn is Idle and the screen is
/// free, Ctrl+P works, and nothing is sent into the live run — the queue
/// waits, visibly.
#[tokio::test]
async fn interaction_completed_run_lingers_turn_idle_nothing_sent() {
    let lingering = turn(vec![reply(), completed()], ScriptedEnd::WaitForCancel);
    let (mut app, _provider) = app_with_interaction("ip-linger", 1293, vec![lingering]);
    let managed = app.pool.interactive_managed_mut(1293).unwrap();
    managed.session.produce_pr = true;
    let screen = InteractionScreen::for_managed(app.pool.interactive_managed(1293).unwrap());
    app.screen_state.interaction_screen = Some(screen);

    app.dispatch_interaction_turn(1293, "first".into(), "opus".into())
        .await;
    refresh_view(&mut app, 1293);
    queue_text(&mut app, "next");
    pump_session_events(&mut app).await;
    refresh_view(&mut app, 1293);

    let session = &app.pool.interactive_managed(1293).unwrap().session;
    assert_eq!(
        session.turn_state,
        TurnState::Idle,
        "Completed frees the turn"
    );
    assert_eq!(session.queued.as_deref(), Some("next"));
    assert!(
        app.screen_state
            .interaction_screen
            .as_ref()
            .unwrap()
            .pushup_enabled()
    );
    assert!(
        drawn(&mut app).contains("waiting for the agent process to exit"),
        "the queue says why it waits"
    );

    // Ctrl+P and Enter work, but join the queue instead of a live run.
    let action = press(
        &mut app,
        key_event_with_modifiers(KeyCode::Char('p'), KeyModifiers::CONTROL),
    );
    assert!(action.starts_with("QueueInteractionTurn"), "got {action}");
    queue_text(&mut app, "more");
    assert!(sent_turns(&app).is_empty(), "nothing sent into a live run");
    let queued = app
        .pool
        .interactive_managed(1293)
        .unwrap()
        .session
        .queued
        .clone();
    let queued = queued.unwrap_or_default();
    assert!(
        queued.starts_with("next\n\n") && queued.contains("/pushup") && queued.ends_with("more")
    );
}

/// A successful run that also wrote to stderr sends `Error { stderr }` next
/// to `Completed` (headless sends it after; other orders are possible). The
/// turn completed, so the queued message is still sent at run end.
#[tokio::test]
async fn interaction_stderr_error_does_not_hold_the_queue() {
    let stderr = || StreamEvent::Error {
        message: "warning: something on stderr".into(),
    };
    for (name, events) in [
        (
            "completed then stderr",
            vec![reply(), completed(), stderr()],
        ),
        (
            "stderr then completed",
            vec![reply(), stderr(), completed()],
        ),
    ] {
        let (mut app, _p) = app_with_interaction("ip-stderr", 1293, vec![turn(events, ok_end())]);
        app.dispatch_interaction_turn(1293, "first".into(), "opus".into())
            .await;
        refresh_view(&mut app, 1293);
        queue_text(&mut app, "next");
        pump_session_events(&mut app).await;
        assert_eq!(sent_turns(&app), vec!["next".to_string()], "{name}");
    }
}
