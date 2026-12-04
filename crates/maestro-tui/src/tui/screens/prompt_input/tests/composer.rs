//! Composer keys and launch (#1271, design §02.10): `⏎` is a newline, `⌃S`
//! opens the shared launch dialog with the prompt read-only, and the Run
//! settings stop replaces the `Produce PR` / `Interaction` checkboxes and
//! the hidden `⌃U` toggle.

use super::*;
use crate::tui::widgets::launch_dialog::{LaunchFocus, LaunchMode};

fn settings_focused(text: &str) -> PromptInputScreen {
    let mut s = screen_with_prompt(text);
    s.refresh_detected_refs();
    s.handle_input(&key_event(KeyCode::Tab), InputMode::Normal); // settings
    assert!(s.is_settings_focused());
    s
}

#[test]
fn prompt_enter_is_newline() {
    let mut screen = screen_with_prompt("first line");
    let action = screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
    assert!(
        matches!(action, ScreenAction::None),
        "⏎ must never launch, got {action:?}"
    );
    assert!(screen.launch_dialog.is_none(), "⏎ must not open the dialog");
    screen.handle_input(&key_event(KeyCode::Char('x')), InputMode::Insert);
    assert_eq!(screen.editor_text(), "first line\nx");
}

#[test]
fn prompt_ctrl_s_opens_launch_dialog() {
    let mut screen = screen_with_prompt("fix the login bug");
    let action = screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Insert);
    assert!(matches!(action, ScreenAction::None), "⌃S only opens");
    let dialog = screen.launch_dialog.as_ref().expect("⌃S opens the dialog");
    assert_eq!(dialog.editor_text(), "fix the login bug");
    assert_eq!(dialog.focus, LaunchFocus::Mode, "prompt is not a field");

    // Read-only: typing, pasting and Tab do not reach the prompt.
    screen.handle_input(&key_event(KeyCode::Char('x')), InputMode::Insert);
    screen.handle_input(&key_event(KeyCode::Tab), InputMode::Insert);
    screen.handle_input(
        &crossterm::event::Event::Paste("pasted".into()),
        InputMode::Insert,
    );
    let dialog = screen.launch_dialog.as_ref().expect("still open");
    assert_eq!(dialog.editor_text(), "fix the login bug");
    assert_eq!(dialog.focus, LaunchFocus::Mode);
    assert_eq!(screen.editor_text(), "fix the login bug");

    // ⏎ in the dialog launches the prompt.
    match screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert) {
        ScreenAction::LaunchPromptSession(cfg) => assert_eq!(cfg.prompt, "fix the login bug"),
        other => panic!("expected LaunchPromptSession, got {other:?}"),
    }
}

#[test]
fn prompt_ctrl_s_with_empty_prompt_says_why() {
    let mut screen = screen_with_prompt("   ");
    let action = screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Insert);
    assert!(matches!(action, ScreenAction::None));
    assert!(screen.launch_dialog.is_none());
    assert_eq!(
        screen.status_message.as_deref(),
        Some("Type a prompt first")
    );
}

#[test]
fn prompt_dialog_esc_goes_back_with_text_kept() {
    let mut screen = screen_with_prompt("keep me");
    screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Insert);
    let action = screen.handle_input(&key_event(KeyCode::Esc), InputMode::Insert);
    assert!(
        matches!(action, ScreenAction::None),
        "Esc closes the dialog only"
    );
    assert!(screen.launch_dialog.is_none());
    assert_eq!(screen.editor_text(), "keep me");
}

#[test]
fn prompt_dialog_mode_is_the_launched_mode() {
    let mut screen = screen_with_prompt("chat with me");
    screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Insert);
    screen.handle_input(&key_event(KeyCode::Down), InputMode::Insert); // Chat → PR
    screen.handle_input(&key_event(KeyCode::Down), InputMode::Insert); // Chat, stays open
    match screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert) {
        ScreenAction::LaunchPromptSession(cfg) => {
            assert_eq!(
                (cfg.produce_pr, cfg.interaction),
                LaunchMode::ChatOpen.flags()
            );
        }
        other => panic!("expected LaunchPromptSession, got {other:?}"),
    }
}

#[test]
fn prompt_ctrl_u_is_freed() {
    let mut screen = screen_with_prompt("fix #10 and #11");
    screen.refresh_detected_refs();
    screen.handle_input(&ctrl_key(KeyCode::Char('u')), InputMode::Insert);
    assert_eq!(screen.link, IssueLink::MentionOnly, "⌃U no longer toggles");
}

#[test]
fn prompt_settings_change_mode_and_link() {
    let mut screen = settings_focused("fix #10 and #11");
    // Issue row first: → picks one PR for both issues.
    screen.handle_input(&key_event(KeyCode::Right), InputMode::Normal);
    assert_eq!(screen.link, IssueLink::OnePr);
    // ↓ to Mode, Space steps it.
    screen.handle_input(&key_event(KeyCode::Down), InputMode::Normal);
    screen.handle_input(&key_event(KeyCode::Char(' ')), InputMode::Normal);
    assert_eq!(screen.mode, LaunchMode::ChatUntilPr);
    // ⏎ on a settings row does nothing.
    let action = screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    assert!(matches!(action, ScreenAction::None));
    assert!(screen.launch_dialog.is_none());
}

#[test]
fn prompt_one_pr_needs_two_refs() {
    let mut screen = settings_focused("fix #10 only");
    screen.handle_input(&key_event(KeyCode::Right), InputMode::Normal);
    assert_eq!(screen.link, IssueLink::MentionOnly);
}

#[test]
fn prompt_one_pr_launches_unified_session() {
    let mut screen = settings_focused("fix #10 and #11");
    screen.handle_input(&key_event(KeyCode::Right), InputMode::Normal);
    screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Normal);
    match screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal) {
        ScreenAction::LaunchUnifiedSession(cfg) => {
            let numbers: Vec<u64> = cfg.issues.iter().map(|(n, _)| *n).collect();
            assert_eq!(numbers, vec![10, 11]);
        }
        other => panic!("expected LaunchUnifiedSession, got {other:?}"),
    }
}

#[test]
fn prompt_launch_defaults_seed_mode() {
    let screen = PromptInputScreen::new().with_launch_defaults((false, true));
    assert_eq!(screen.mode, LaunchMode::ChatOpen);
}

#[test]
fn prompt_ctrl_z_undoes_last_edit() {
    let mut screen = screen_with_prompt("hello");
    screen.handle_input(&key_event(KeyCode::Char('x')), InputMode::Insert);
    assert_eq!(screen.editor_text(), "hellox");
    screen.handle_input(&ctrl_key(KeyCode::Char('z')), InputMode::Insert);
    assert_eq!(screen.editor_text(), "hello");
}

#[test]
fn prompt_dialog_mode_header_names_key_without_note() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut screen = screen_with_prompt("ship it");
    screen.handle_input(&ctrl_key(KeyCode::Char('s')), InputMode::Insert);
    let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
    let theme = crate::tui::theme::Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let buf = terminal.backend().buffer();
    let header = (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .find(|row| row.contains("MODE"))
        .expect("MODE header drawn");
    assert!(header.contains("↑↓ choose"), "key hint kept: {header}");
    // #1662: Mode is applied now, so the 'not applied yet' note is gone.
    assert!(!header.contains("not applied"), "note removed: {header}");
}

#[test]
fn prompt_help_tab_row_follows_focus_order() {
    use crate::tui::navigation::keymap::KeymapProvider;
    let tab = mock_screen()
        .keybindings()
        .into_iter()
        .flat_map(|g| g.bindings)
        .find(|b| b.key == "Tab")
        .expect("Tab row");
    assert_eq!(tab.description, "Next: editor → Run settings → images");
}
