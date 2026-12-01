use super::*;

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    })
}

#[test]
fn slash_enters_search_mode() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    assert!(!screen.sidebar_search_active);
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    assert!(screen.sidebar_search_active);
}

#[test]
fn typing_in_search_appends_to_query() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "agen".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    assert_eq!(screen.sidebar_search, "agen");
}

#[test]
fn backspace_pops_query_char() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "abc".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    screen.handle_input(&key(KeyCode::Backspace), InputMode::Normal);
    assert_eq!(screen.sidebar_search, "ab");
}

#[test]
fn enter_exits_search_and_keeps_query() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "th".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    screen.handle_input(&key(KeyCode::Enter), InputMode::Normal);
    assert!(!screen.sidebar_search_active);
    assert_eq!(screen.sidebar_search, "th");
}

#[test]
fn esc_clears_query_and_exits_search() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "th".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    screen.handle_input(&key(KeyCode::Esc), InputMode::Normal);
    assert!(!screen.sidebar_search_active);
    assert!(screen.sidebar_search.is_empty());
}

#[test]
fn visible_indices_filters_by_substring_case_insensitive() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.sidebar_search = "th".into();
    let visible = screen.sidebar_visible_indices();
    let labels: Vec<&str> = visible
        .iter()
        .map(|&idx| SettingsTab::ALL[idx].label())
        .collect();
    // "th" is a case-insensitive substring of the labels "GitHub", "Theme"
    // and "TurboQuant", and of field key paths or labels in "Budget"
    // (threshold) and "Sessions" (overflow_threshold). Order is alphabetical.
    assert_eq!(
        labels,
        vec!["Budget", "GitHub", "Sessions", "Theme", "TurboQuant"]
    );

    screen.sidebar_search = "TH".into();
    let visible_upper = screen.sidebar_visible_indices();
    assert_eq!(visible, visible_upper, "search is case-insensitive");
}

#[test]
fn visible_indices_returns_all_when_query_empty() {
    let screen = SettingsScreen::new(make_config(), make_flags());
    let visible = screen.sidebar_visible_indices();
    assert_eq!(visible.len(), SettingsTab::ALPHABETICAL_INDICES.len());
}

#[test]
fn visible_indices_empty_when_no_match() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.sidebar_search = "zzz_no_match".into();
    let visible = screen.sidebar_visible_indices();
    assert!(visible.is_empty());
}

#[test]
fn slash_inside_search_is_a_literal_not_a_re_entry() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    assert!(screen.sidebar_search_active);
    assert_eq!(screen.sidebar_search, "/");
}

#[test]
fn typing_into_search_clamps_active_tab_into_visible_set() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    // Initial active = Advanced (first alphabetical).
    assert_eq!(screen.active_tab(), SettingsTab::Advanced);
    // Move active to Project so the filter has something to exclude.
    screen.jump_to_tab(SettingsTab::Project);
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    // "prov" matches only "Providers" (label for SettingsTab::Agents) —
    // Project is excluded.
    for c in "prov".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    assert_eq!(screen.active_tab(), SettingsTab::Agents);
}

#[test]
fn tab_cycles_only_visible_when_filter_active() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    // "th" matches Budget, GitHub, Sessions, Theme, TurboQuant (alphabetical).
    for c in "th".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    // Exit search so Tab is interpreted as navigation, not text input.
    screen.handle_input(&key(KeyCode::Enter), InputMode::Normal);
    // clamp moved active to first visible (Budget).
    assert_eq!(screen.active_tab(), SettingsTab::Budget);
    screen.handle_input(&key(KeyCode::Tab), InputMode::Normal);
    assert_eq!(screen.active_tab(), SettingsTab::GitHub);
    screen.handle_input(&key(KeyCode::Tab), InputMode::Normal);
    assert_eq!(screen.active_tab(), SettingsTab::Sessions);
}

#[test]
fn back_tab_cycles_only_visible_when_filter_active() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "th".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    screen.handle_input(&key(KeyCode::Enter), InputMode::Normal);
    // active = Budget (first visible); BackTab wraps to last visible (TurboQuant).
    screen.handle_input(&key(KeyCode::BackTab), InputMode::Normal);
    assert_eq!(screen.active_tab(), SettingsTab::TurboQuant);
}

#[test]
fn esc_clears_filter_and_restores_full_tab_traversal() {
    let mut screen = SettingsScreen::new(make_config(), make_flags());
    screen.handle_input(&key(KeyCode::Char('/')), InputMode::Normal);
    for c in "th".chars() {
        screen.handle_input(&key(KeyCode::Char(c)), InputMode::Normal);
    }
    // Active is now Budget (first visible match).
    screen.handle_input(&key(KeyCode::Esc), InputMode::Normal);
    assert!(screen.sidebar_search.is_empty());
    // With filter cleared, Tab walks the full alphabetical list — next
    // alphabetical after Budget is Flags.
    screen.handle_input(&key(KeyCode::Tab), InputMode::Normal);
    assert_eq!(screen.active_tab(), SettingsTab::Flags);
}

/// Search matches every setting, not only category names (#1278).
/// A query hits a category when one of its fields has the query in its
/// key path or its schema label.
#[test]
fn settings_search_all_fields() {
    let idx_of = |tab: SettingsTab| {
        SettingsTab::ALL
            .iter()
            .position(|t| *t == tab)
            .expect("tab is in ALL")
    };
    let mut screen = SettingsScreen::new(make_config(), make_flags());

    // Key path of a nested Sessions field: no category name contains it.
    screen.sidebar_search = "overflow_threshold".into();
    assert!(
        screen
            .sidebar_visible_indices()
            .contains(&idx_of(SettingsTab::Sessions)),
        "key path must find the Sessions category"
    );

    // Schema label of a Sessions field, in a different case.
    screen.sidebar_search = "STALL TIMEOUT".into();
    assert!(
        screen
            .sidebar_visible_indices()
            .contains(&idx_of(SettingsTab::Sessions)),
        "schema label must find the Sessions category"
    );

    // Key path of a Budget field.
    screen.sidebar_search = "per_session_usd".into();
    assert_eq!(
        screen.sidebar_visible_indices(),
        vec![idx_of(SettingsTab::Budget)],
        "only the category with the field is visible"
    );
}
