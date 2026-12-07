//! Issue #1729: a sync with no edit must not turn absent optional fields of
//! dynamic entries (`[agents.<id>]`, `[teams.<id>]`, role overrides) into
//! `Some("")`. Every test builds the real `SettingsScreen`, edits with real
//! key presses and runs the real `sync_widgets_to_config`.

use super::entry_keys::{
    AGENTS_TAB, TEAMS_TAB, entries_config, focus_field, map_mut, press, replace_text, typed,
};
use crate::config::schema::dynamic::AGENTS_ENTRY_FIELDS;
use crate::flags::store::FeatureFlags;
use crate::tui::screens::settings::SettingsScreen;
use crate::tui::screens::settings::schema_tab::widgets::entry_state::EntryState;
use crossterm::event::KeyCode;

#[test]
fn no_edit_sync_keeps_entry_config_equal_to_original() {
    let original = entries_config();
    let mut screen = SettingsScreen::new(original.clone(), FeatureFlags::default());

    screen.sync_widgets_to_config();

    assert_eq!(
        screen.config, original,
        "a no-edit sync must not change agents/modes/teams entries"
    );
    assert!(
        !screen.is_dirty(),
        "a no-edit sync must not mark the config dirty"
    );
}

#[test]
fn no_edit_sync_keeps_every_absent_optional_entry_field_none() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    screen.sync_widgets_to_config();

    // The loader fills `base_url` for ollama, so it is checked on `claude`
    // only; `local` keeps its loaded default (covered by the equality test).
    let agents = &screen.config.agents.entries;
    let claude = &agents["claude"];
    assert_eq!(claude.command, None, "agents.claude.command");
    assert_eq!(claude.base_url, None, "agents.claude.base_url");
    assert_eq!(claude.model, None, "agents.claude.model");
    assert_eq!(claude.sandbox, None, "agents.claude.sandbox");
    assert_eq!(claude.api_key_env, None, "agents.claude.api_key_env");
    assert_eq!(
        claude.permission_mode, None,
        "agents.claude.permission_mode"
    );
    assert_eq!(claude.transport, None, "agents.claude.transport");
    let local = &agents["local"];
    assert_eq!(local.model, None, "agents.local.model");
    assert_eq!(local.api_key_env, None, "agents.local.api_key_env");
    assert_eq!(local.num_ctx, None, "agents.local.num_ctx");
    assert_eq!(screen.config.modes["quick"].permission_mode, None);
    let team = &screen.config.teams["review"];
    assert_eq!(team.min_agents, None, "teams.review.min_agents");
    assert_eq!(screen.config.teams["child"].primitive, None);
    let o = &team.role_overrides["reviewer"];
    assert_eq!(o.agent.as_deref(), Some("claude"));
    assert_eq!(o.mode, None);
    assert_eq!(o.model_override, None);
    assert_eq!(o.prompt_addendum, None);
    assert_eq!(o.fallback_agent, None);
}

#[test]
fn clearing_a_present_agent_model_removes_the_key() {
    let mut config = entries_config();
    config
        .agents
        .entries
        .get_mut("claude")
        .expect("claude")
        .model = Some("opus".to_string());
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());

    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "model");
    replace_text(map, "");
    screen.sync_widgets_to_config();

    assert_eq!(screen.config, entries_config());
}

#[test]
fn typing_an_absent_agent_model_writes_only_that_key() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "model");
    replace_text(map, "sonnet");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .agents
        .entries
        .get_mut("claude")
        .expect("claude")
        .model = Some("sonnet".to_string());
    assert_eq!(screen.config, expected);
}

#[test]
fn typing_then_clearing_a_role_override_field() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, TEAMS_TAB);
    focus_field(map, "review", "role_overrides");
    // Down walks the nested role editor: strip -> agent -> mode.
    press(map, KeyCode::Down);
    press(map, KeyCode::Down);

    replace_text(map, "review");
    screen.sync_widgets_to_config();
    let mut expected = entries_config();
    let reviewer = expected
        .teams
        .get_mut("review")
        .and_then(|t| t.role_overrides.get_mut("reviewer"))
        .expect("reviewer override");
    reviewer.mode = Some("review".to_string());
    assert_eq!(screen.config, expected);

    replace_text(map_mut(&mut screen, TEAMS_TAB), "");
    screen.sync_widgets_to_config();
    assert_eq!(screen.config, entries_config());
}

#[test]
fn adding_then_deleting_a_min_agent() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, TEAMS_TAB);
    focus_field(map, "review", "min_agents");

    press(map, KeyCode::Char('a'));
    typed(map, "claude");
    press(map, KeyCode::Enter);
    screen.sync_widgets_to_config();
    let mut expected = entries_config();
    expected.teams.get_mut("review").expect("review").min_agents = Some(vec!["claude".to_string()]);
    assert_eq!(screen.config, expected);

    press(map_mut(&mut screen, TEAMS_TAB), KeyCode::Char('d'));
    screen.sync_widgets_to_config();
    assert_eq!(screen.config, entries_config());
}

#[test]
fn required_and_non_optional_entry_strings_still_write_empty() {
    let mut config = entries_config();
    config.teams.get_mut("review").expect("review").extends = "base".to_string();
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());
    let map = map_mut(&mut screen, TEAMS_TAB);
    focus_field(map, "review", "extends");
    replace_text(map, "");

    let teams_toml = map.serialize_to_toml();
    // `extends` is a plain `String` on `TeamConfig`: clearing it writes "".
    assert_eq!(
        teams_toml["review"].get("extends").and_then(|v| v.as_str()),
        Some("")
    );
    // `kind` is required: a loaded entry always writes it.
    let agents_toml = map_mut(&mut screen, AGENTS_TAB).serialize_to_toml();
    assert_eq!(
        agents_toml["claude"].get("kind").and_then(|v| v.as_str()),
        Some("claude")
    );
    assert!(
        agents_toml["claude"].get("model").is_none(),
        "an empty optional entry field must be omitted"
    );
}

#[test]
fn new_entry_still_writes_its_defaults() {
    let entry = EntryState::build("agents", "fresh", AGENTS_ENTRY_FIELDS, None);
    let v = entry.to_toml(AGENTS_ENTRY_FIELDS);

    assert_eq!(v.get("kind").and_then(|v| v.as_str()), Some("claude"));
    assert_eq!(v.get("enabled").and_then(|v| v.as_bool()), Some(true));
    assert!(v.get("model").is_none(), "empty optional stays omitted");
}
