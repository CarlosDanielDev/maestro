//! Test helpers for #1729: drive a Settings `DynamicMapWidget` with real
//! key presses, so entry fields see the same input path as the user (and
//! the "touched" tracking in `EntryState` runs).

use crate::config::Config;
use crate::tui::screens::settings::SettingsScreen;
use crate::tui::screens::settings::schema_tab::widgets::DynamicMapWidget;
use crate::tui::screens::settings::schema_tab::widgets::dynamic_map::MapFocus;
use crate::tui::widgets::WidgetKind;
use crossterm::event::{KeyCode, KeyEvent};

pub(super) const AGENTS_TAB: usize = 7;
pub(super) const MODES_TAB: usize = 8;
pub(super) const TEAMS_TAB: usize = 9;

/// Every optional entry field is absent here, except `role_overrides.
/// reviewer.agent`, which keeps the override table non-empty. `child`
/// inherits its `primitive` through `extends`; `quick` has no
/// `permission_mode`.
pub(super) const ENTRIES_TOML: &str = concat!(
    "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
    "[sessions]\n",
    "[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n",
    "[github]\n",
    "[notifications]\ndesktop = true\nslack = false\n",
    "[agents]\ndefault = \"claude\"\n",
    "[agents.claude]\nkind = \"claude\"\n",
    "[agents.local]\nkind = \"ollama\"\n",
    "[modes.quick]\nsystem_prompt = \"Be quick\"\n",
    "[teams.review]\nprimitive = \"pipeline\"\nimplementer = \"claude\"\n",
    "[teams.review.role_overrides.reviewer]\nagent = \"claude\"\n",
    "[teams.child]\nextends = \"review\"\n",
);

pub(super) fn entries_config() -> Config {
    toml::from_str(ENTRIES_TOML).expect("ENTRIES_TOML must parse")
}

pub(super) fn press(map: &mut DynamicMapWidget, code: KeyCode) {
    map.handle_input(KeyEvent::from(code));
}

pub(super) fn typed(map: &mut DynamicMapWidget, text: &str) {
    for c in text.chars() {
        press(map, KeyCode::Char(c));
    }
}

pub(super) fn map_mut(screen: &mut SettingsScreen, tab: usize) -> &mut DynamicMapWidget {
    screen.fields_per_tab[tab]
        .iter_mut()
        .find_map(|f| match &mut f.widget {
            WidgetKind::DynamicMap(m) => Some(m),
            _ => None,
        })
        .unwrap_or_else(|| panic!("tab {tab} must have a DynamicMap"))
}

fn focused_label(map: &DynamicMapWidget) -> Option<String> {
    let MapFocus::EntryField(n) = map.focus() else {
        return None;
    };
    let field = map.active_entry()?.fields.get(*n)?;
    Some(field.widget.label().to_string())
}

/// Make entry `id` active and focus its field whose label ends in
/// `.<key>`, with `]` and Tab as the user would.
pub(super) fn focus_field(map: &mut DynamicMapWidget, id: &str, key: &str) {
    for _ in 0..20 {
        if map.active_entry().is_some_and(|e| e.id == id) {
            break;
        }
        press(map, KeyCode::Char(']'));
    }
    assert!(map.active_entry().is_some_and(|e| e.id == id), "entry {id}");
    let suffix = format!(".{key}");
    for _ in 0..40 {
        if focused_label(map).is_some_and(|l| l.ends_with(&suffix)) {
            return;
        }
        press(map, KeyCode::Tab);
    }
    panic!("field {key} of {id} never got focus");
}

/// The value of the focused Dropdown.
pub(super) fn focused_choice(map: &DynamicMapWidget) -> String {
    let MapFocus::EntryField(n) = map.focus() else {
        panic!("no field focused");
    };
    match &map.active_entry().expect("active entry").fields[*n].widget {
        WidgetKind::Dropdown(d) => d.selected_value().to_string(),
        other => panic!("{} is not a Dropdown", other.label()),
    }
}

/// Press Right on the focused Dropdown until it shows `value`.
pub(super) fn choose(map: &mut DynamicMapWidget, value: &str) {
    for _ in 0..12 {
        if focused_choice(map) == value {
            return;
        }
        press(map, KeyCode::Right);
    }
    panic!("{value} never selected");
}

/// Replace the focused TextField's text: Enter, erase, type, Enter.
pub(super) fn replace_text(map: &mut DynamicMapWidget, text: &str) {
    press(map, KeyCode::Enter);
    press(map, KeyCode::End);
    for _ in 0..64 {
        press(map, KeyCode::Backspace);
    }
    typed(map, text);
    press(map, KeyCode::Enter);
}
