//! #1293: tool calls and the reported per-turn cost on the interactive
//! pipeline. Split from `interaction_pipeline_tests.rs`
//! (file-size budget); reuses its scripted-provider helpers.

#![cfg(test)]

use super::interaction_pipeline_tests::{app_with_interaction, pump_session_events, scripted_turn};
use crate::agent_provider::test_fakes::{ScriptedEnd, ScriptedTurn};
use crate::session::interaction::{ToolStatus, TurnRole, TurnState};
use crate::session::types::StreamEvent;
use crate::tui::app::App;
use crate::tui::screens::{InteractionView, Screen};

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

fn draw_screen(app: &mut App, issue: u64) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    refresh_view(app, issue);
    let theme = crate::tui::theme::Theme::dark();
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    let screen = app.screen_state.interaction_screen.as_mut().unwrap();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    format!("{:?}", terminal.backend())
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

fn tool_use(tool: &str, command: &str) -> StreamEvent {
    StreamEvent::ToolUse {
        tool: tool.into(),
        file_path: None,
        command_preview: Some(command.into()),
        subagent_name: None,
    }
}

fn tool_result(tool: &str, is_error: bool) -> StreamEvent {
    StreamEvent::ToolResult {
        tool: tool.into(),
        is_error,
    }
}

/// Run one scripted turn of `events` and return `(arg, status)` per call.
async fn fold_calls(name: &str, mut events: Vec<StreamEvent>) -> Vec<(String, ToolStatus)> {
    events.push(StreamEvent::Completed { cost_usd: 0.01 });
    let turn = ScriptedTurn {
        events,
        end: ScriptedEnd::Ok {
            exit_code: Some(0),
            session_id: Some("conv-1293"),
        },
    };
    let (mut app, _provider) = app_with_interaction(name, 1293, vec![turn]);
    app.dispatch_interaction_turn(1293, "go".into(), "opus".into())
        .await;
    pump_session_events(&mut app).await;
    let session = &app.pool.interactive_managed(1293).unwrap().session;
    (session.turns[1].tools.iter())
        .map(|t| (t.arg.clone(), t.status))
        .collect()
}

/// Claude's results carry no tool name (`tool: "unknown"` from the PTY
/// parser, empty from headless): each result settles the oldest running
/// call, so every row ends ✓ or ✗, never `(no result)`.
#[tokio::test]
async fn interaction_tool_result_without_name_settles_oldest_call() {
    let calls = fold_calls(
        "ip-tools-unknown",
        vec![
            tool_use("Read", "src/main.rs"),
            tool_use("Bash", "cargo test"),
            tool_result("unknown", false),
            tool_result("", true),
        ],
    )
    .await;
    assert_eq!(
        calls,
        vec![
            ("src/main.rs".to_string(), ToolStatus::Ok),
            ("cargo test".to_string(), ToolStatus::Err),
        ]
    );
}

/// Parallel calls of the same tool: results come back in call order, so the
/// first result (an error) lands on the first call, not the newest.
#[tokio::test]
async fn interaction_parallel_same_name_results_land_in_order() {
    let calls = fold_calls(
        "ip-tools-parallel",
        vec![
            tool_use("Bash", "cargo test"),
            tool_use("Bash", "cargo clippy"),
            tool_result("Bash", true),
            tool_result("Bash", false),
        ],
    )
    .await;
    assert_eq!(
        calls,
        vec![
            ("cargo test".to_string(), ToolStatus::Err),
            ("cargo clippy".to_string(), ToolStatus::Ok),
        ]
    );
}
