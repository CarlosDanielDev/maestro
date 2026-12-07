//! Issue #1729, rule "write when touched": a key absent from a loaded
//! entry stays absent until the user changes its widget. Any change, even
//! one that ends on the value the widget showed, writes the chosen value,
//! because an absent `permission_mode` / `primitive` inherits (sessions /
//! `extends`) instead of meaning the shown default.

use super::entry_keys::{
    AGENTS_TAB, ENTRIES_TOML, MODES_TAB, TEAMS_TAB, choose, entries_config, focus_field, map_mut,
    press, typed,
};
use crate::config::Config;
use crate::flags::store::FeatureFlags;
use crate::orchestration::team::RoleOverride;
use crate::orchestration::types::Primitive;
use crate::tui::screens::settings::SettingsScreen;
use crossterm::event::KeyCode;

#[test]
fn permission_mode_picked_back_to_default_is_written() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "permission_mode");

    choose(map, "plan");
    choose(map, "default");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .agents
        .entries
        .get_mut("claude")
        .expect("claude")
        .permission_mode = Some("default".to_string());
    assert_eq!(screen.config, expected);
}

#[test]
fn changing_an_absent_permission_mode_writes_only_that_key() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "permission_mode");

    choose(map, "plan");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .agents
        .entries
        .get_mut("claude")
        .expect("claude")
        .permission_mode = Some("plan".to_string());
    assert_eq!(screen.config, expected);
}

#[test]
fn mode_permission_mode_picked_back_to_default_is_written() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, MODES_TAB);
    focus_field(map, "quick", "permission_mode");

    choose(map, "plan");
    choose(map, "default");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .modes
        .get_mut("quick")
        .expect("quick")
        .permission_mode = Some("default".to_string());
    assert_eq!(screen.config, expected);
}

#[test]
fn absent_team_primitive_picked_as_pipeline_is_written() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, TEAMS_TAB);
    focus_field(map, "child", "primitive");

    choose(map, "fan-out");
    choose(map, "pipeline");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected.teams.get_mut("child").expect("child").primitive = Some(Primitive::Pipeline);
    assert_eq!(screen.config, expected);
}

#[test]
fn transport_changed_and_back_is_written() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "transport");

    choose(map, "interactive");
    choose(map, "headless");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .agents
        .entries
        .get_mut("claude")
        .expect("claude")
        .transport = Some("headless".to_string());
    assert_eq!(screen.config, expected, "a touched field writes its value");
}

#[test]
fn cancelled_bypass_on_an_absent_permission_mode_keeps_it_absent() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, AGENTS_TAB);
    focus_field(map, "claude", "permission_mode");
    choose(map, "bypassPermissions");
    assert!(screen.bypass_request_pending());

    screen.resolve_bypass_request(false);
    screen.sync_widgets_to_config();

    assert_eq!(screen.config, entries_config());
}

#[test]
fn add_modal_entry_writes_kind_and_defaults() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = map_mut(&mut screen, AGENTS_TAB);
    press(map, KeyCode::Char('a'));
    typed(map, "fresh");
    press(map, KeyCode::Enter);
    let fresh = map
        .serialize_to_toml()
        .get("fresh")
        .cloned()
        .expect("the Add modal must create agents.fresh");

    assert_eq!(fresh.get("kind").and_then(|v| v.as_str()), Some("claude"));
    assert_eq!(fresh.get("enabled").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        fresh.get("permission_mode").and_then(|v| v.as_str()),
        Some("default")
    );
    assert_eq!(
        fresh.get("transport").and_then(|v| v.as_str()),
        Some("headless")
    );
    assert!(fresh.get("model").is_none(), "empty optional stays omitted");

    screen.sync_widgets_to_config();
    let agent = &screen.config.agents.entries["fresh"];
    assert_eq!(agent.kind, crate::config::AgentKind::Claude);
}

#[test]
fn empty_role_override_table_survives_save_and_reload() -> anyhow::Result<()> {
    let mut config = entries_config();
    let review = config.teams.get_mut("review").expect("review");
    review
        .role_overrides
        .insert("architect".to_string(), RoleOverride::default());

    let saved = config.save_into_str(ENTRIES_TOML)?;
    let reloaded: Config = toml::from_str(&saved)?;

    assert_eq!(
        reloaded.teams["review"].role_overrides.get("architect"),
        Some(&RoleOverride::default()),
        "saved text:\n{saved}"
    );
    Ok(())
}
