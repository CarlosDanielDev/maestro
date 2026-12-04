//! App-level prompt flow (#1271): the draft survives leaving the screen,
//! and a launch hands images to the session as image paths.

use crate::tui::app::{self, helpers::launch_prompt_session};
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
    // Goes through `launch_prompt_session`, the whole body of the
    // `TuiCommand::LaunchPromptSession` arm, so the queued session is the
    // one the pool spawns.
    let mut app = crate::tui::make_test_app("maestro-1271-images");
    // The launch records history; keep that write in a temp dir.
    let dir = tempfile::TempDir::new().unwrap();
    app.prompt_history =
        crate::state::prompt_history::PromptHistoryStore::new(dir.path().join("history.json"), 10);
    app.pending_session_launches.clear();
    launch_prompt_session(
        &mut app,
        PromptSessionConfig {
            prompt: "look at this".into(),
            image_paths: vec!["/tmp/a.png".into(), "/tmp/b.jpg".into()],
            agent_id: None,
            produce_pr: true,
            interaction: false,
        },
    );
    let session = app
        .pending_session_launches
        .last()
        .expect("the launch queues a session");
    assert_eq!(
        session.image_paths,
        vec![PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.jpg")]
    );
    assert_eq!(session.prompt, "look at this", "no [Attached image] text");
    let recorded = app.prompt_history.entries().last().expect("history entry");
    assert_eq!(recorded.session_id, Some(session.id));
}

/// #1662: the Run settings Mode reaches the queued prompt session.
#[test]
fn prompt_launch_applies_mode() {
    use crate::session::types::SessionMode;
    use crate::tui::widgets::launch_dialog::LaunchMode;
    let mut app = crate::tui::make_test_app("maestro-1662-prompt-mode");
    let dir = tempfile::TempDir::new().unwrap();
    app.prompt_history =
        crate::state::prompt_history::PromptHistoryStore::new(dir.path().join("history.json"), 10);
    for (mode, session_mode) in [
        (LaunchMode::Autonomous, SessionMode::OneShot),
        (LaunchMode::ChatUntilPr, SessionMode::Interactive),
        (LaunchMode::ChatOpen, SessionMode::Interactive),
    ] {
        let (produce_pr, interaction) = mode.flags();
        launch_prompt_session(
            &mut app,
            PromptSessionConfig {
                prompt: "go".into(),
                image_paths: vec![],
                agent_id: None,
                produce_pr,
                interaction,
            },
        );
        let session = app.pending_session_launches.last().unwrap();
        assert_eq!(session.session_mode, session_mode, "{mode:?}");
        assert_eq!(session.produce_pr, produce_pr, "{mode:?}");
    }
}

/// #1662: the one-PR launch carries the chosen Mode to the session it queues.
#[test]
fn unified_launch_applies_mode() {
    use crate::session::types::SessionMode;
    use crate::tui::widgets::launch_dialog::LaunchMode;
    let mut app = crate::tui::make_test_app("maestro-1662-unified-mode");
    for (mode, session_mode) in [
        (LaunchMode::Autonomous, SessionMode::OneShot),
        (LaunchMode::ChatUntilPr, SessionMode::Interactive),
        (LaunchMode::ChatOpen, SessionMode::Interactive),
    ] {
        app.handle_data_event(app::TuiDataEvent::UnifiedIssues(
            Ok(vec![issue(10), issue(11)]),
            Some("go".into()),
            None,
            mode.flags(),
            Vec::new(),
        ));
        let session = app.pending_session_launches.last().unwrap();
        assert_eq!(session.issue_numbers, vec![10, 11]);
        assert_eq!(session.session_mode, session_mode, "{mode:?}");
        assert_eq!(session.produce_pr, mode.flags().0, "{mode:?}");
    }
}

fn issue(number: u64) -> crate::provider::types::Issue {
    crate::provider::types::Issue {
        number,
        title: format!("Issue {number}"),
        body: String::new(),
        labels: Vec::new(),
        state: "open".to_string(),
        html_url: format!("https://github.com/owner/repo/issues/{number}"),
        milestone: None,
        assignees: Vec::new(),
    }
}

/// #1663: a one-PR launch keeps the attached images, like a single launch:
/// the screen puts them on the config, and the queued session has them.
#[test]
fn unified_launch_keeps_image_paths() {
    let mut screen = super::mock_screen();
    screen.set_editor_text("fix #10 and #11");
    screen.refresh_detected_refs();
    screen.link = crate::tui::screens::prompt_input::IssueLink::OnePr;
    screen.image_paths = vec!["/tmp/a-1663.png".into(), "/tmp/b-1663.png".into()];
    let config = match super::launch(&mut screen) {
        ScreenAction::LaunchUnifiedSession(config) => config,
        other => panic!("expected LaunchUnifiedSession, got {other:?}"),
    };

    let mut app = crate::tui::make_test_app("maestro-1663-unified-images");
    app.handle_data_event(app::TuiDataEvent::UnifiedIssues(
        Ok(vec![issue(10), issue(11)]),
        config.custom_prompt,
        config.agent_id,
        (config.produce_pr, config.interaction),
        config.image_paths,
    ));
    let session = app.pending_session_launches.last().unwrap();
    assert_eq!(
        session.image_paths,
        vec![
            PathBuf::from("/tmp/a-1663.png"),
            PathBuf::from("/tmp/b-1663.png")
        ]
    );
}
