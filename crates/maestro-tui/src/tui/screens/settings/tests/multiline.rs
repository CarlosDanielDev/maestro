//! A multi-line config string survives Settings untouched (#1725 judge
//! round): the single-line `TextField` must not flatten a value the user
//! never edited, even when another field's change syncs every tab.

use super::*;

const PROMPT: &str = "line1\nline2\r\nline3";

fn screen_with_multiline_guardrail() -> SettingsScreen {
    let mut config = make_config();
    config.sessions.guardrail_prompt = Some(PROMPT.to_string());
    SettingsScreen::new(config, make_flags())
}

#[test]
fn untouched_multiline_value_round_trips_byte_identical() {
    let mut screen = screen_with_multiline_guardrail();
    screen.sync_widgets_to_config();
    assert_eq!(
        screen.config.sessions.guardrail_prompt.as_deref(),
        Some(PROMPT),
        "a sync with no edit must keep the value byte-identical"
    );
    // `is_dirty()` is not asserted: a no-edit sync already turns empty
    // optional strings into `Some("")` (see `config/agents.rs`), which is
    // unrelated to this field.
}

#[test]
fn unrelated_toggle_keeps_multiline_value_byte_identical() {
    let mut screen = screen_with_multiline_guardrail();
    let toggle = screen
        .fields_per_tab
        .iter_mut()
        .flatten()
        .find_map(|f| match &mut f.widget {
            WidgetKind::Toggle(t) => Some(t),
            _ => None,
        })
        .expect("a schema toggle");
    toggle.value = !toggle.value;
    screen.sync_widgets_to_config();
    assert_eq!(
        screen.config.sessions.guardrail_prompt.as_deref(),
        Some(PROMPT),
        "the untouched prompt must not be flattened"
    );
}
