//! App-level prompt flow (#1271): the draft survives leaving the screen,
//! and a launch hands images to the session as image paths.

use crate::tui::app::{self, helpers::build_prompt_session};
use crate::tui::screen_dispatch::handle_screen_action;
use crate::tui::screens::{PromptSessionConfig, ScreenAction};
use std::path::PathBuf;

fn open_prompt(app: &mut app::App) {
    handle_screen_action(app, ScreenAction::Push(app::TuiMode::PromptInput));
}

fn prompt_text(app: &app::App) -> String {
    app.screen_state
        .prompt_input_screen
        .as_ref()
        .expect("prompt screen open")
        .editor_text()
}

#[test]
fn prompt_draft_survives_pop() {
    let mut app = crate::tui::make_test_app("maestro-1271-draft");
    open_prompt(&mut app);
    app.screen_state
        .prompt_input_screen
        .as_mut()
        .unwrap()
        .set_editor_text("half-written\nprompt");

    handle_screen_action(&mut app, ScreenAction::Pop);
    assert!(app.screen_state.prompt_input_screen.is_none());

    open_prompt(&mut app);
    assert_eq!(prompt_text(&app), "half-written\nprompt");
}

#[test]
fn prompt_draft_is_gone_after_launch() {
    let mut app = crate::tui::make_test_app("maestro-1271-draft-launch");
    open_prompt(&mut app);
    app.screen_state
        .prompt_input_screen
        .as_mut()
        .unwrap()
        .set_editor_text("ship it");
    handle_screen_action(&mut app, ScreenAction::Pop);
    open_prompt(&mut app);
    handle_screen_action(
        &mut app,
        ScreenAction::LaunchPromptSession(PromptSessionConfig {
            prompt: "ship it".into(),
            image_paths: vec![],
            agent_id: None,
            produce_pr: true,
            interaction: false,
        }),
    );

    open_prompt(&mut app);
    assert_eq!(prompt_text(&app), "", "a launched prompt is not a draft");
}

#[test]
fn prompt_launch_passes_image_paths() {
    let app = crate::tui::make_test_app("maestro-1271-images");
    let session = build_prompt_session(
        &app,
        PromptSessionConfig {
            prompt: "look at this".into(),
            image_paths: vec!["/tmp/a.png".into(), "/tmp/b.jpg".into()],
            agent_id: None,
            produce_pr: true,
            interaction: false,
        },
    );
    assert_eq!(
        session.image_paths,
        vec![PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.jpg")]
    );
    assert_eq!(session.prompt, "look at this", "no [Attached image] text");
}
