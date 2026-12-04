//! Interaction queue (#1665): one message typed mid-turn waits for a safe
//! turn boundary — a real result line and a bound conversation id — and is
//! sent once. Fakes cover the three judge findings of #1660: the late id
//! bind, the synthetic `Completed` after a crash, and a run that never
//! returns (a lingering background child, #1139).

#![cfg(test)]

use super::App;
use super::interaction_pipeline_tests::{app_with_interaction, pump_session_events};
use crate::agent_provider::test_fakes::{ScriptedEnd, ScriptedTurn};
use crate::session::manager::{SESSION_BOUND_CODE, TURN_NO_RESULT_CODE};
use crate::session::types::StreamEvent;
use crate::tui::app::TuiCommand;
use crate::tui::navigation::InputMode;
use crate::tui::screens::test_helpers::{key_event, key_event_with_modifiers};
use crate::tui::screens::{InteractionView, Screen, ScreenAction};
use crate::tui::theme::Theme;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

const ISSUE: u64 = 1665;
const CONV: &str = "conv-1665";

fn turn(events: Vec<StreamEvent>, end: ScriptedEnd) -> ScriptedTurn {
    ScriptedTurn { events, end }
}

fn answer(text: &str) -> StreamEvent {
    StreamEvent::AssistantMessage {
        text: text.to_string(),
    }
}

fn real_result() -> StreamEvent {
    StreamEvent::Completed { cost_usd: 0.05 }
}

fn ok(session_id: Option<&'static str>) -> ScriptedEnd {
    ScriptedEnd::Ok {
        exit_code: Some(0),
        session_id,
    }
}

/// Refresh the screen from the live session (the draw loop's job).
fn sync_view(app: &mut App) {
    let view = InteractionView::from_session(
        &app.pool
            .interactive_managed(ISSUE)
            .expect("live interaction")
            .session,
    );
    screen(app).set_view(view);
}

fn screen(app: &mut App) -> &mut crate::tui::screens::InteractionScreen {
    app.screen_state
        .interaction_screen
        .as_mut()
        .expect("screen open")
}

/// Type `text` and press ⏎ while the turn streams: queued, never sent.
fn type_and_enter_mid_turn(app: &mut App, text: &str) {
    sync_view(app);
    let s = screen(app);
    assert!(s.is_streaming(), "the turn must still stream");
    for c in text.chars() {
        s.handle_input(&key_event(KeyCode::Char(c)), InputMode::Insert);
    }
    let action = s.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
    assert_eq!(action, ScreenAction::None, "⏎ mid-turn queues, never sends");
}

/// Prompts of the `SendInteractionTurn` commands the app has queued.
fn sends(app: &App) -> Vec<String> {
    app.pending_commands
        .iter()
        .filter_map(|c| match c {
            TuiCommand::SendInteractionTurn { prompt, .. } => Some(prompt.clone()),
            _ => None,
        })
        .collect()
}

/// Run the queued follow-up the way the main loop does.
async fn run_pending_sends(app: &mut App) {
    for command in std::mem::take(&mut app.pending_commands) {
        if let TuiCommand::SendInteractionTurn {
            issue_number,
            prompt,
            model,
        } = command
        {
            app.dispatch_interaction_turn(issue_number, prompt, model)
                .await;
        }
    }
    pump_session_events(app).await;
}

fn screen_text(app: &mut App) -> String {
    let theme = Theme::dark();
    let mut term = Terminal::new(TestBackend::new(100, 30)).expect("test backend");
    term.draw(|f| screen(app).draw(f, f.area(), &theme))
        .expect("draw");
    let buf = term.backend().buffer();
    buf.content().iter().map(|c| c.symbol()).collect()
}

#[tokio::test]
async fn interaction_queue_mid_turn() {
    let (mut app, provider) = app_with_interaction(
        "iq-mid-turn",
        ISSUE,
        vec![
            turn(vec![answer("first"), real_result()], ok(Some(CONV))),
            turn(vec![answer("second"), real_result()], ok(Some(CONV))),
        ],
    );
    app.dispatch_interaction_turn(ISSUE, "go".into(), "opus".into())
        .await;
    type_and_enter_mid_turn(&mut app, "next");
    type_and_enter_mid_turn(&mut app, "more");
    assert!(sends(&app).is_empty(), "nothing is sent mid-turn");

    pump_session_events(&mut app).await;
    // The first turn binds the id only when `run` returns (after Completed):
    // the send waits for it, then goes once with both lines.
    assert_eq!(sends(&app), vec!["next\nmore".to_string()]);
    pump_session_events(&mut app).await;
    assert_eq!(sends(&app).len(), 1, "sent once");

    run_pending_sends(&mut app).await;
    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].prompt, "next\nmore");
    assert_eq!(requests[1].resume_session_id.as_deref(), Some(CONV));
    drop(requests);

    // No bound id: the queue waits, so it never opens a new, empty
    // conversation.
    let (mut app, provider) = app_with_interaction(
        "iq-mid-turn-unbound",
        ISSUE,
        vec![turn(vec![answer("first"), real_result()], ok(None))],
    );
    app.dispatch_interaction_turn(ISSUE, "go".into(), "opus".into())
        .await;
    type_and_enter_mid_turn(&mut app, "next");
    pump_session_events(&mut app).await;
    assert!(sends(&app).is_empty(), "no id bound: nothing is sent");
    assert_eq!(provider.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn interaction_queue_kept_after_crash() {
    let no_result = StreamEvent::Warning {
        code: TURN_NO_RESULT_CODE.to_string(),
        message: "stream ended without a result".to_string(),
    };
    let (mut app, provider) = app_with_interaction(
        "iq-crash",
        ISSUE,
        vec![turn(
            vec![
                answer("partial"),
                no_result,
                StreamEvent::Completed { cost_usd: 0.0 },
            ],
            ok(Some(CONV)),
        )],
    );
    app.dispatch_interaction_turn(ISSUE, "go".into(), "opus".into())
        .await;
    type_and_enter_mid_turn(&mut app, "next");

    pump_session_events(&mut app).await;
    assert!(sends(&app).is_empty(), "a crashed turn sends nothing");
    assert_eq!(provider.requests.lock().unwrap().len(), 1);

    // The queue is kept: ⏎ on the idle composer sends it.
    sync_view(&mut app);
    let action = screen(&mut app).handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
    assert_eq!(
        action,
        ScreenAction::SendInteractionTurn {
            issue_number: ISSUE,
            prompt: "next".to_string(),
        }
    );
}

#[tokio::test]
async fn interaction_queue_after_lingering_run() {
    // The provider binds the id in-stream and sends a real result, but `run`
    // never returns: a background child of the agent holds stdout open.
    let bound = StreamEvent::Warning {
        code: SESSION_BOUND_CODE.to_string(),
        message: CONV.to_string(),
    };
    let (mut app, provider) = app_with_interaction(
        "iq-lingering",
        ISSUE,
        vec![
            turn(
                vec![bound, answer("first"), real_result()],
                ScriptedEnd::WaitForCancel,
            ),
            turn(vec![answer("second"), real_result()], ok(Some(CONV))),
        ],
    );
    app.dispatch_interaction_turn(ISSUE, "go".into(), "opus".into())
        .await;
    type_and_enter_mid_turn(&mut app, "next");

    pump_session_events(&mut app).await;
    assert_eq!(sends(&app), vec!["next".to_string()]);

    run_pending_sends(&mut app).await;
    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests.len(), 2, "the follow-up started");
    assert_eq!(requests[1].resume_session_id.as_deref(), Some(CONV));
}

#[tokio::test]
async fn interaction_pushup_never_queued() {
    let (mut app, provider) = app_with_interaction(
        "iq-pushup",
        ISSUE,
        vec![turn(vec![answer("first"), real_result()], ok(Some(CONV)))],
    );
    app.dispatch_interaction_turn(ISSUE, "go".into(), "opus".into())
        .await;
    sync_view(&mut app);
    let ctrl_p = key_event_with_modifiers(KeyCode::Char('p'), KeyModifiers::CONTROL);
    let action = screen(&mut app).handle_input(&ctrl_p, InputMode::Insert);
    assert_eq!(action, ScreenAction::None, "Ctrl+P is refused mid-turn");
    assert!(
        screen_text(&mut app).contains("Ctrl+P waits for the turn to end"),
        "the refusal is said on screen"
    );

    pump_session_events(&mut app).await;
    assert!(sends(&app).is_empty(), "Ctrl+P was never queued");
    assert_eq!(provider.requests.lock().unwrap().len(), 1);
}
