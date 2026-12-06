//! Bracketed paste reaches the add-entry modal through the real app path
//! (`App::handle_paste` → `SettingsScreen` → widget → `AddEntryModal`, #972).

use super::*;
use crate::tui::app::TuiMode;

/// Type `ac`, move Left, then hand the screen to an `App` in Settings mode
/// and paste `bb` the way the run loop does. Enter then submits the id.
fn paste_bb_between_a_and_c(mut screen: SettingsScreen) -> SettingsScreen {
    for c in "ac".chars() {
        screen.handle_input(&key_event(KeyCode::Char(c)), InputMode::Normal);
    }
    screen.handle_input(&key_event(KeyCode::Left), InputMode::Normal);

    let mut app = crate::tui::make_test_app("settings-paste-972");
    app.screen_state.settings_screen = Some(screen);
    app.tui_mode = TuiMode::Settings;
    app.handle_paste("bb");

    let mut screen = app
        .screen_state
        .settings_screen
        .take()
        .expect("settings screen");
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    screen
}

#[test]
fn paste_reaches_providers_add_entry_modal() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.jump_to_tab(SettingsTab::Agents);
    screen.handle_input(&key_event(KeyCode::Down), InputMode::Normal);
    screen.handle_input(&key_event(KeyCode::Char('a')), InputMode::Normal);

    let screen = paste_bb_between_a_and_c(screen);

    let WidgetKind::DynamicMap(dm) = &screen.fields_per_tab[7][1].widget else {
        panic!("expected the Providers DynamicMap at idx 1");
    };
    let ids: Vec<&str> = dm.entries().iter().map(|e| e.id.as_str()).collect();
    assert!(
        ids.contains(&"abbc"),
        "paste must land mid-string, got {ids:?}"
    );
}

#[test]
fn paste_reaches_completion_gates_add_entry_modal() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.jump_to_tab(SettingsTab::Sessions);
    screen.handle_input(&key_event(KeyCode::Char('a')), InputMode::Normal);
    let field = screen.field_index;
    let tab = screen.active_tab;

    let screen = paste_bb_between_a_and_c(screen);

    let WidgetKind::DynamicRows(rows) = &screen.fields_per_tab[tab][field].widget else {
        panic!("expected the completion-gates DynamicRows");
    };
    let ids: Vec<&str> = rows.rows().iter().map(|r| r.id.as_str()).collect();
    assert!(
        ids.contains(&"abbc"),
        "paste must land mid-string, got {ids:?}"
    );
}

/// A schema text field (#1725): Enter edits `project.repo` (`owner/repo`),
/// Left x4 puts the cursor before `repo`, and the run loop's paste lands
/// there through `App::handle_paste`. Enter ends the edit.
#[test]
fn paste_reaches_schema_text_field() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.jump_to_tab(SettingsTab::Project);
    let tab = screen.active_tab;
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    for _ in 0..4 {
        screen.handle_input(&key_event(KeyCode::Left), InputMode::Normal);
    }

    let mut app = crate::tui::make_test_app("settings-paste-1725");
    app.screen_state.settings_screen = Some(screen);
    app.tui_mode = TuiMode::Settings;
    app.handle_paste("my-");

    let mut screen = app
        .screen_state
        .settings_screen
        .take()
        .expect("settings screen");
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);

    let WidgetKind::TextInput(w) = &screen.fields_per_tab[tab][0].widget else {
        panic!("expected the project.repo text field at idx 0");
    };
    assert_eq!(w.value(), "owner/my-repo", "paste must land mid-string");
    assert_eq!(screen.config.project.repo, "owner/my-repo");
}
