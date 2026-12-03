//! #1293: tool calls, per-turn cost and the one queued message on the
//! interactive pipeline. Split from `interaction_pipeline_tests.rs`
//! (file-size budget); reuses its scripted-provider helpers.

#![cfg(test)]

use super::interaction_pipeline_tests::{app_with_interaction, pump_session_events, scripted_turn};
use crate::agent_provider::test_fakes::{ScriptedEnd, ScriptedTurn};
use crate::session::interaction::{ToolStatus, TurnRole, TurnState};
use crate::session::types::StreamEvent;
use crate::tui::app::{App, TuiCommand};
use crate::tui::navigation::InputMode;
use crate::tui::screens::test_helpers::key_event;
use crate::tui::screens::{InteractionView, Screen};
use crossterm::event::KeyCode;

/// Refresh the open screen from the live session, as `ui::draw` does.
fn refresh_view(app: &mut App, issue: u64) {
    let view = InteractionView::from_session(
        &app.pool
            .interactive_managed(issue)
            .expect("live interaction")
            .session,
    );
    app.screen_state
        .interaction_screen
        .as_mut()
        .expect("screen open")
        .set_view(view);
}

/// Type `text` + Enter into the open screen and run the action it returns.
fn type_and_enter(app: &mut App, text: &str) {
    for c in text.chars() {
        let screen = app.screen_state.interaction_screen.as_mut().unwrap();
        let action = screen.handle_input(&key_event(KeyCode::Char(c)), InputMode::Insert);
        crate::tui::screen_dispatch::handle_screen_action(app, action);
    }
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    let action = screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
    crate::tui::screen_dispatch::handle_screen_action(app, action);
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

fn draw_screen(app: &mut App, issue: u64) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    refresh_view(app, issue);
    let theme = crate::tui::theme::Theme::dark();
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    format!("{:?}", terminal.backend())
}

/// Typing during a turn queues one message (a second Enter appends to it),
/// and the turn's completion sends exactly that one message.
#[tokio::test]
async fn interaction_queue_mid_turn() {
    let (mut app, _provider) = app_with_interaction(
        "ip-queue",
        1293,
        vec![scripted_turn("working", "conv-1293")],
    );
    app.dispatch_interaction_turn(1293, "first".into(), "opus".into())
        .await;
    refresh_view(&mut app, 1293);
    assert!(
        app.screen_state
            .interaction_screen
            .as_ref()
            .unwrap()
            .is_streaming(),
        "the turn is still streaming: its events are not pumped yet"
    );

    type_and_enter(&mut app, "also add tests");
    type_and_enter(&mut app, "and docs");
    assert!(sent_turns(&app).is_empty(), "nothing is sent mid-turn");
    let queued = app
        .pool
        .interactive_managed(1293)
        .unwrap()
        .session
        .queued
        .clone();
    assert_eq!(queued.as_deref(), Some("also add tests\n\nand docs"));
    assert!(
        draw_screen(&mut app, 1293).contains("QUEUED"),
        "the queued message is visible"
    );

    pump_session_events(&mut app).await;

    assert_eq!(
        sent_turns(&app),
        vec!["also add tests\n\nand docs".to_string()]
    );
    let session = &app.pool.interactive_managed(1293).unwrap().session;
    assert_eq!(session.queued, None, "the queue is taken when it is sent");
}

/// A finished turn carries the cost the provider reported, and the screen
/// shows it. A provider that reports 0 gets no cost on the turn.
#[tokio::test]
async fn interaction_turn_cost() {
    let (mut app, _provider) = app_with_interaction(
        "ip-cost",
        1293,
        vec![
            scripted_turn("first answer", "conv-1293"),
            ScriptedTurn {
                events: vec![
                    StreamEvent::AssistantMessage {
                        text: "no cost here".into(),
                    },
                    StreamEvent::Completed { cost_usd: 0.0 },
                ],
                end: ScriptedEnd::Ok {
                    exit_code: Some(0),
                    session_id: Some("conv-1293"),
                },
            },
        ],
    );
    app.dispatch_interaction_turn(1293, "go".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;

    let turns = &app.pool.interactive_managed(1293).unwrap().session.turns;
    assert_eq!(turns[1].role, TurnRole::Agent);
    assert_eq!(turns[1].cost_usd, Some(0.05));
    assert!(
        draw_screen(&mut app, 1293).contains("reported $0.05"),
        "the provider's number, labelled as reported"
    );

    app.dispatch_interaction_turn(1293, "again".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;
    let turns = &app.pool.interactive_managed(1293).unwrap().session.turns;
    assert_eq!(turns[3].cost_usd, None, "0 reported means no cost shown");
}

/// ToolUse / ToolResult fold into the streaming agent turn, in order, with
/// the result's error flag as the status.
#[tokio::test]
async fn interaction_tool_calls_fold_into_turn() {
    let turn = ScriptedTurn {
        events: vec![
            StreamEvent::ToolUse {
                tool: "Read".into(),
                file_path: Some("src/main.rs".into()),
                command_preview: None,
                subagent_name: None,
            },
            StreamEvent::ToolResult {
                tool: "Read".into(),
                is_error: false,
            },
            StreamEvent::ToolUse {
                tool: "Bash".into(),
                file_path: None,
                command_preview: Some("cargo test".into()),
                subagent_name: None,
            },
            StreamEvent::ToolResult {
                tool: "Bash".into(),
                is_error: true,
            },
            StreamEvent::ToolUse {
                tool: "Edit".into(),
                file_path: Some("src/lib.rs".into()),
                command_preview: None,
                subagent_name: None,
            },
            StreamEvent::Completed { cost_usd: 0.12 },
        ],
        end: ScriptedEnd::Ok {
            exit_code: Some(0),
            session_id: Some("conv-1293"),
        },
    };
    let (mut app, _provider) = app_with_interaction("ip-tools", 1293, vec![turn]);
    app.dispatch_interaction_turn(1293, "go".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;

    let session = &app.pool.interactive_managed(1293).unwrap().session;
    assert_eq!(session.turn_state, TurnState::Idle);
    let calls: Vec<(&str, &str, ToolStatus)> = session.turns[1]
        .tools
        .iter()
        .map(|t| (t.name.as_str(), t.arg.as_str(), t.status))
        .collect();
    assert_eq!(
        calls,
        vec![
            ("Read", "src/main.rs", ToolStatus::Ok),
            ("Bash", "cargo test", ToolStatus::Err),
            ("Edit", "src/lib.rs", ToolStatus::Running),
        ]
    );
}

/// A turn that fails does not send the queued message: it stays queued and
/// visible, and goes out with the next Enter (here an empty one).
#[tokio::test]
async fn interaction_queue_kept_after_failed_turn() {
    let failing = ScriptedTurn {
        events: vec![StreamEvent::Error {
            message: "rate limited".into(),
        }],
        end: ScriptedEnd::Ok {
            exit_code: Some(1),
            session_id: Some("conv-1293"),
        },
    };
    let (mut app, _provider) = app_with_interaction("ip-queue-fail", 1293, vec![failing]);
    app.dispatch_interaction_turn(1293, "first".into(), "opus".into())
        .await;
    refresh_view(&mut app, 1293);
    type_and_enter(&mut app, "then this");
    pump_session_events(&mut app).await;

    assert!(sent_turns(&app).is_empty(), "a failed turn sends nothing");
    let session = &app.pool.interactive_managed(1293).unwrap().session;
    assert_eq!(session.queued.as_deref(), Some("then this"));
    assert!(
        draw_screen(&mut app, 1293).contains("not sent (turn failed)"),
        "the screen says why it is still queued"
    );

    type_and_enter(&mut app, "");
    assert_eq!(sent_turns(&app), vec!["then this".to_string()]);
    let session = &app.pool.interactive_managed(1293).unwrap().session;
    assert_eq!(session.queued, None);
}

/// The queued message is sent only after the provider run has ended and
/// bound the conversation id, never on `Completed` while the run is still
/// live; running the command then resumes the bound conversation.
#[tokio::test]
async fn interaction_queue_sends_after_run_ends_and_resumes() {
    let (mut app, provider) = app_with_interaction(
        "ip-queue-resume",
        1293,
        vec![
            scripted_turn("working", "conv-1293"),
            scripted_turn("done", "conv-1293"),
        ],
    );
    app.dispatch_interaction_turn(1293, "first".into(), "opus".into())
        .await;
    refresh_view(&mut app, 1293);
    type_and_enter(&mut app, "queued one");

    // Handle the run's events one by one: the send may appear only once
    // the conversation id is bound and no turn is streaming.
    while let Ok(Some(evt)) =
        tokio::time::timeout(std::time::Duration::from_millis(250), app.event_rx.recv()).await
    {
        app.handle_session_event(evt);
        if !sent_turns(&app).is_empty() {
            let session = &app.pool.interactive_managed(1293).unwrap().session;
            assert_eq!(
                session.agent_session_id.as_deref(),
                Some("conv-1293"),
                "queued turn sent before the run bound its conversation id"
            );
            assert_eq!(session.turn_state, TurnState::Idle);
        }
    }
    assert_eq!(sent_turns(&app), vec!["queued one".to_string()]);

    // Run the command the main loop would run.
    let model = "opus".to_string();
    app.dispatch_interaction_turn(1293, "queued one".into(), model)
        .await;
    pump_session_events(&mut app).await;
    let requests = provider.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].prompt, "queued one");
    assert_eq!(requests[1].resume_session_id.as_deref(), Some("conv-1293"));
}
