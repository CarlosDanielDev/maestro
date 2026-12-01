//! `github.auto_merge` is a danger row: marked ▲, and turning it on needs the
//! typed confirmation (#1278).

use super::*;
use crate::tui::screens::test_helpers::key_event_with_modifiers;
use ratatui::{Terminal, backend::TestBackend};

fn github_tab_index() -> usize {
    SettingsTab::ALL
        .iter()
        .position(|t| *t == SettingsTab::GitHub)
        .expect("GitHub is a tab")
}

/// Focuses the `auto_merge` row on the GitHub tab.
fn focus_auto_merge(screen: &mut SettingsScreen) {
    screen.jump_to_tab(SettingsTab::GitHub);
    let idx = screen.fields_per_tab[github_tab_index()]
        .iter()
        .position(|f| f.widget.label() == "auto_merge")
        .expect("auto_merge row exists");
    screen.field_index = idx;
}

fn auto_merge_value(screen: &SettingsScreen) -> bool {
    let field = screen.fields_per_tab[github_tab_index()]
        .iter()
        .find(|f| f.widget.label() == "auto_merge")
        .expect("auto_merge row exists");
    match &field.widget {
        WidgetKind::Toggle(t) => t.value,
        _ => panic!("auto_merge is a toggle"),
    }
}

fn type_keys(screen: &mut SettingsScreen, text: &str) {
    for c in text.chars() {
        screen.handle_input(&key_event(KeyCode::Char(c)), InputMode::Normal);
    }
}

#[test]
fn auto_merge_on_requires_typed_confirm() {
    let (mut screen, _f) = screen_with_config_path();
    focus_auto_merge(&mut screen);

    // The row carries the danger marker.
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let drawn: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(drawn.contains("▲"), "auto_merge must show the ▲ marker");

    // Space asks first; the value stays off.
    screen.handle_input(&key_event(KeyCode::Char(' ')), InputMode::Normal);
    assert!(
        screen.auto_merge_confirm.is_some(),
        "Space must open the confirm"
    );
    assert!(!auto_merge_value(&screen));

    // Enter with nothing typed does not turn it on.
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    assert!(screen.auto_merge_confirm.is_some());
    assert!(!auto_merge_value(&screen));

    // The typed word, then Enter, turns it on.
    type_keys(&mut screen, "CONFIRM");
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    assert!(screen.auto_merge_confirm.is_none());
    assert!(auto_merge_value(&screen));
    assert!(
        screen.config.github.auto_merge,
        "the config follows the row"
    );
}

/// The typed confirm is drawn, so the user sees what to type (#1278).
#[test]
fn auto_merge_confirm_draws_the_typed_word() {
    let (mut screen, _f) = screen_with_config_path();
    focus_auto_merge(&mut screen);
    screen.handle_input(&key_event(KeyCode::Char(' ')), InputMode::Normal);
    assert!(screen.auto_merge_confirm_open());

    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let drawn: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(
        drawn.contains("Turn on auto-merge?"),
        "the confirm title must be drawn"
    );
    assert!(drawn.contains("CONFIRM"), "the typed word must be drawn");
}

/// Toggle accepts Enter with any modifier, so the confirm must too (#1278).
#[test]
fn auto_merge_modified_enter_also_opens_confirm() {
    for modifiers in [KeyModifiers::SHIFT, KeyModifiers::ALT] {
        let (mut screen, _f) = screen_with_config_path();
        focus_auto_merge(&mut screen);
        screen.handle_input(
            &key_event_with_modifiers(KeyCode::Enter, modifiers),
            InputMode::Normal,
        );
        assert!(
            screen.auto_merge_confirm_open(),
            "Enter with {modifiers:?} must open the confirm"
        );
        assert!(
            !auto_merge_value(&screen),
            "{modifiers:?}+Enter must not turn it on"
        );
    }
}
