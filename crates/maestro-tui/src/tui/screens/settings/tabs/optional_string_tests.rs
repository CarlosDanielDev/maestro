//! Issue #1727: a sync with no edit must not turn absent optional strings
//! into `Some("")`. Every test builds the real `SettingsScreen` and runs
//! the real `sync_widgets_to_config`.

use crate::config::Config;
use crate::flags::store::FeatureFlags;
use crate::tui::screens::settings::SettingsScreen;
use crate::tui::widgets::WidgetKind;

const PROJECT_TAB: usize = 0;
const NOTIFICATIONS_TAB: usize = 4;

/// Every top-level optional string field is absent here.
const MINIMAL_TOML: &str = concat!(
    "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
    "[sessions]\n",
    "[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n",
    "[github]\n",
    "[notifications]\ndesktop = true\nslack = false\n",
);

fn minimal_config() -> Config {
    toml::from_str(MINIMAL_TOML).expect("MINIMAL_TOML must parse")
}

fn text_input_mut<'a>(
    screen: &'a mut SettingsScreen,
    tab: usize,
    label: &str,
) -> &'a mut crate::tui::widgets::TextField {
    let field = screen.fields_per_tab[tab]
        .iter_mut()
        .find(|f| f.widget.label() == label)
        .unwrap_or_else(|| panic!("{label} widget must exist on tab {tab}"));
    match &mut field.widget {
        WidgetKind::TextInput(w) => w,
        _ => panic!("{label} must be a TextInput"),
    }
}

#[test]
fn no_edit_sync_keeps_config_equal_to_original() {
    let original = minimal_config();
    let mut screen = SettingsScreen::new(original.clone(), FeatureFlags::default());

    screen.sync_widgets_to_config();

    assert_eq!(
        screen.config, original,
        "a no-edit sync must not change config"
    );
    assert!(
        !screen.is_dirty(),
        "a no-edit sync must not mark the config dirty"
    );
}

#[test]
fn no_edit_sync_keeps_absent_optional_strings_none() {
    let mut screen = SettingsScreen::new(minimal_config(), FeatureFlags::default());

    screen.sync_widgets_to_config();

    let c = &screen.config;
    assert_eq!(c.project.language, None);
    assert_eq!(c.project.build_command, None);
    assert_eq!(c.project.test_command, None);
    assert_eq!(c.project.run_command, None);
    assert_eq!(c.sessions.guardrail_prompt, None);
    assert_eq!(c.notifications.slack_webhook_url, None);
}

#[test]
fn clearing_a_present_optional_string_writes_none() {
    let mut config = minimal_config();
    config.project.build_command = Some("cargo build".to_string());
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());

    text_input_mut(&mut screen, PROJECT_TAB, "build_command").set_value("");
    screen.sync_widgets_to_config();

    assert_eq!(screen.config.project.build_command, None);
}

#[test]
fn typing_into_an_absent_optional_string_writes_some() {
    let mut screen = SettingsScreen::new(minimal_config(), FeatureFlags::default());

    text_input_mut(&mut screen, PROJECT_TAB, "language").set_value("rust");
    screen.sync_widgets_to_config();

    assert_eq!(screen.config.project.language.as_deref(), Some("rust"));
}

#[test]
fn flipping_one_toggle_changes_only_that_key() -> anyhow::Result<()> {
    let original = minimal_config();
    let mut screen = SettingsScreen::new(original.clone(), FeatureFlags::default());

    let desktop = screen.fields_per_tab[NOTIFICATIONS_TAB]
        .iter_mut()
        .find(|f| f.widget.label() == "desktop")
        .expect("desktop toggle must exist");
    match &mut desktop.widget {
        WidgetKind::Toggle(w) => w.value = false,
        _ => panic!("desktop must be a Toggle"),
    }
    screen.sync_widgets_to_config();

    let mut expected = original;
    expected.notifications.desktop = false;
    assert_eq!(
        toml::Value::try_from(&screen.config)?,
        toml::Value::try_from(&expected)?,
        "only notifications.desktop may differ from the original"
    );
    assert_eq!(screen.config, expected);
    Ok(())
}
