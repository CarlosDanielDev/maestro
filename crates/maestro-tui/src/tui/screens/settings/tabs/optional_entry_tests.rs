//! Issue #1729: a sync with no edit must not turn absent optional fields of
//! dynamic entries (`[agents.<id>]`, `[teams.<id>]`, role overrides) into
//! `Some("")`. Every test builds the real `SettingsScreen` and runs the real
//! `sync_widgets_to_config`.

use crate::config::Config;
use crate::config::schema::dynamic::AGENTS_ENTRY_FIELDS;
use crate::flags::store::FeatureFlags;
use crate::tui::screens::settings::SettingsScreen;
use crate::tui::screens::settings::schema_tab::widgets::DynamicMapWidget;
use crate::tui::screens::settings::schema_tab::widgets::entry_state::EntryState;
use crate::tui::widgets::{Dropdown, ListEditor, TextField, WidgetKind};

const AGENTS_TAB: usize = 7;
const TEAMS_TAB: usize = 9;

/// Every optional entry field is absent here, except `role_overrides.
/// reviewer.agent`, which keeps the override table non-empty.
const ENTRIES_TOML: &str = concat!(
    "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
    "[sessions]\n",
    "[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n",
    "[github]\n",
    "[notifications]\ndesktop = true\nslack = false\n",
    "[agents]\ndefault = \"claude\"\n",
    "[agents.claude]\nkind = \"claude\"\n",
    "[agents.local]\nkind = \"ollama\"\n",
    "[teams.review]\nprimitive = \"pipeline\"\nimplementer = \"claude\"\n",
    "[teams.review.role_overrides.reviewer]\nagent = \"claude\"\n",
);

fn entries_config() -> Config {
    toml::from_str(ENTRIES_TOML).expect("ENTRIES_TOML must parse")
}

fn dynamic_map_mut(screen: &mut SettingsScreen, tab: usize) -> &mut DynamicMapWidget {
    screen.fields_per_tab[tab]
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::DynamicMap(m) => Some(m),
            _ => None,
        })
        .unwrap_or_else(|| panic!("tab {tab} must have a DynamicMap"))
}

fn agent_text_mut<'a>(screen: &'a mut SettingsScreen, id: &str, key: &str) -> &'a mut TextField {
    let label = format!("agents.{id}.{key}");
    let entry = dynamic_map_mut(screen, AGENTS_TAB)
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("agent entry {id} must exist"));
    entry
        .fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::TextInput(t) if t.label == label => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} must be a TextInput"))
}

fn min_agents_mut(screen: &mut SettingsScreen) -> &mut ListEditor {
    let entry = dynamic_map_mut(screen, TEAMS_TAB)
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == "review")
        .expect("team entry review must exist");
    entry
        .fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::ListEditor(l) if l.label.ends_with(".min_agents") => Some(l),
            _ => None,
        })
        .expect("min_agents must be a ListEditor")
}

fn reviewer_override_text_mut<'a>(screen: &'a mut SettingsScreen, key: &str) -> &'a mut TextField {
    let team = dynamic_map_mut(screen, TEAMS_TAB)
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == "review")
        .expect("team entry review must exist");
    let overrides = team
        .fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::DynamicMap(m) => Some(m),
            _ => None,
        })
        .expect("role_overrides must be a DynamicMap");
    let role = overrides
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == "reviewer")
        .expect("reviewer override must exist");
    let suffix = format!(".{key}");
    role.fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::TextInput(t) if t.label.ends_with(&suffix) => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("role override {key} must be a TextInput"))
}

#[test]
fn no_edit_sync_keeps_entry_config_equal_to_original() {
    let original = entries_config();
    let mut screen = SettingsScreen::new(original.clone(), FeatureFlags::default());

    screen.sync_widgets_to_config();

    assert_eq!(
        screen.config, original,
        "a no-edit sync must not change agents/teams entries"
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
    let local = &agents["local"];
    assert_eq!(local.model, None, "agents.local.model");
    assert_eq!(local.api_key_env, None, "agents.local.api_key_env");
    let team = &screen.config.teams["review"];
    assert_eq!(team.min_agents, None, "teams.review.min_agents");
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

    agent_text_mut(&mut screen, "claude", "model").set_value("");
    screen.sync_widgets_to_config();

    assert_eq!(screen.config, entries_config());
}

#[test]
fn typing_an_agent_base_url_writes_only_that_key() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    agent_text_mut(&mut screen, "local", "base_url").set_value("http://localhost:11434");
    screen.sync_widgets_to_config();

    let mut expected = entries_config();
    expected
        .agents
        .entries
        .get_mut("local")
        .expect("local")
        .base_url = Some("http://localhost:11434".to_string());
    assert_eq!(screen.config, expected);
}

#[test]
fn clearing_and_typing_a_role_override_field() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    reviewer_override_text_mut(&mut screen, "mode").set_value("review");
    screen.sync_widgets_to_config();
    let mut expected = entries_config();
    let reviewer = expected
        .teams
        .get_mut("review")
        .and_then(|t| t.role_overrides.get_mut("reviewer"))
        .expect("reviewer override");
    reviewer.mode = Some("review".to_string());
    assert_eq!(screen.config, expected);

    reviewer_override_text_mut(&mut screen, "mode").set_value("");
    screen.sync_widgets_to_config();
    assert_eq!(screen.config, entries_config());
}

#[test]
fn typing_and_clearing_min_agents_list() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    min_agents_mut(&mut screen).items = vec!["claude".to_string()];
    screen.sync_widgets_to_config();
    let mut expected = entries_config();
    expected.teams.get_mut("review").expect("review").min_agents = Some(vec!["claude".to_string()]);
    assert_eq!(screen.config, expected);

    min_agents_mut(&mut screen).items.clear();
    screen.sync_widgets_to_config();
    assert_eq!(screen.config, entries_config());
}

#[test]
fn required_and_non_optional_entry_strings_still_write_empty() {
    let mut config = entries_config();
    config.teams.get_mut("review").expect("review").extends = "base".to_string();
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());
    let team = dynamic_map_mut(&mut screen, TEAMS_TAB)
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == "review")
        .expect("team entry review must exist");
    let extends = team
        .fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::TextInput(t) if t.label.ends_with(".extends") => Some(t),
            _ => None,
        })
        .expect("extends must be a TextInput");
    extends.set_value("");

    let teams_toml = dynamic_map_mut(&mut screen, TEAMS_TAB).serialize_to_toml();
    // `extends` is a plain `String` on `TeamConfig`: clearing it writes "".
    assert_eq!(
        teams_toml["review"].get("extends").and_then(|v| v.as_str()),
        Some("")
    );
    // `kind` is required: a loaded entry always writes it.
    let agents_toml = dynamic_map_mut(&mut screen, AGENTS_TAB).serialize_to_toml();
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

fn claude_dropdown_mut<'a>(screen: &'a mut SettingsScreen, key: &str) -> &'a mut Dropdown {
    let label = format!("agents.claude.{key}");
    dynamic_map_mut(screen, AGENTS_TAB)
        .entries_mut()
        .iter_mut()
        .find(|e| e.id == "claude")
        .expect("agent entry claude must exist")
        .fields
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::Dropdown(d) if d.label == label => Some(d),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} must be a Dropdown"))
}

fn select(d: &mut Dropdown, value: &str) {
    d.selected = d
        .options
        .iter()
        .position(|o| o == value)
        .unwrap_or_else(|| panic!("{value} must be an option"));
}

#[test]
fn changing_an_absent_permission_mode_writes_only_that_key() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    select(claude_dropdown_mut(&mut screen, "permission_mode"), "plan");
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
fn changing_an_absent_field_and_back_keeps_it_absent() {
    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());

    select(claude_dropdown_mut(&mut screen, "transport"), "interactive");
    screen.sync_widgets_to_config();
    assert_eq!(
        screen.config.agents.entries["claude"].transport.as_deref(),
        Some("interactive")
    );

    select(claude_dropdown_mut(&mut screen, "transport"), "headless");
    screen.sync_widgets_to_config();
    assert_eq!(
        screen.config,
        entries_config(),
        "back at the built value, the absent key stays absent"
    );
}

#[test]
fn add_modal_entry_writes_kind_and_defaults() {
    use crossterm::event::{KeyCode, KeyEvent};

    let mut screen = SettingsScreen::new(entries_config(), FeatureFlags::default());
    let map = dynamic_map_mut(&mut screen, AGENTS_TAB);
    map.handle_input(KeyEvent::from(KeyCode::Char('a')));
    for c in "fresh".chars() {
        map.handle_input(KeyEvent::from(KeyCode::Char(c)));
    }
    map.handle_input(KeyEvent::from(KeyCode::Enter));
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
