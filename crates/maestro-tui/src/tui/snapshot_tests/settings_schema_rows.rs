//! Settings rows draw the schema, not the bare key (#1278).
//!
//! Each schema-backed row shows its `FieldSchema` label, default and help.
//! The widget keeps its key label, because the save path finds widgets by
//! label. The schema label, default and help sit on a line under the widget.

use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use crate::config::Config;
use crate::flags::store::FeatureFlags;
use crate::tui::screens::Screen;
use crate::tui::screens::settings::SettingsScreen;
use crate::tui::screens::settings::SettingsTab;
use crate::tui::theme::Theme;

const MINIMAL_TOML: &str = concat!(
    "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
    "[sessions]\nmax_concurrent = 3\nstall_timeout_secs = 1800\ndefault_mode = \"orchestrator\"\nmax_retries = 3\nretry_cooldown_secs = 60\n",
    "[sessions.hollow_retry]\npolicy = \"intent-aware\"\nwork_max_retries = 2\nconsultation_max_retries = 0\n",
    "[sessions.context_overflow]\noverflow_threshold_pct = 70\nauto_fork = true\ncommit_prompt_pct = 50\nmax_fork_depth = 5\n",
    "[sessions.conflict]\nenabled = true\npolicy = \"warn\"\n",
    "[sessions.completion_gates]\nenabled = true\n",
    "[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n",
    "[github]\n",
    "[notifications]\nslack_webhook_url = \"\"\n",
);

/// Renders the Sessions tab at a wide size and returns the screen text,
/// one line per row.
fn sessions_wide_text() -> String {
    let config: Config = toml::from_str(MINIMAL_TOML).expect("MINIMAL_TOML must parse");
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());
    screen.jump_to_tab(SettingsTab::Sessions);
    let theme = Theme::dark();
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("backend must init");
    terminal
        .draw(|f| screen.draw(f, f.area(), &theme))
        .expect("draw must succeed");
    let buf = terminal.backend().buffer().clone();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn settings_sessions_wide_rows_show_schema_label_default_and_help() {
    let text = sessions_wide_text();
    assert!(
        text.contains("Max Concurrent Sessions"),
        "row must show the schema label"
    );
    assert!(
        text.contains("default 3"),
        "row must show the schema default"
    );
    assert!(
        text.contains("Maximum simultaneous Claude sessions"),
        "row must show the schema help"
    );
}

#[test]
fn settings_sessions_wide() {
    assert_snapshot!(sessions_wide_text());
}

/// A schema text field in edit mode draws its text with the real terminal
/// cursor (#1725): after Left x4 on `owner/repo` it sits on the `r` of
/// `repo`, and no fake cursor cell is painted. The snapshot carries the
/// cursor position.
#[test]
fn settings_text_field_edit_cursor_mid_string() {
    use crate::tui::navigation::InputMode;
    use crate::tui::screens::test_helpers::key_event;
    use crossterm::event::KeyCode;

    let config: Config = toml::from_str(MINIMAL_TOML).expect("MINIMAL_TOML must parse");
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());
    screen.jump_to_tab(SettingsTab::Project);
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
    for _ in 0..4 {
        screen.handle_input(&key_event(KeyCode::Left), InputMode::Normal);
    }
    let theme = Theme::dark();
    let mut terminal = Terminal::new(TestBackend::new(100, 20)).expect("backend must init");
    terminal
        .draw(|f| screen.draw(f, f.area(), &theme))
        .expect("draw must succeed");

    let pos = terminal.get_cursor_position().expect("cursor");
    let buf = terminal.backend().buffer().clone();
    let (y, x) = (0..buf.area.height)
        .find_map(|y| {
            let row: String = (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect();
            let at = row.find("repo: owner/repo")?;
            let x = row[..at].chars().count() + "repo: owner/".len();
            Some((y, x as u16))
        })
        .expect("the repo row shows its text");
    assert_eq!((pos.x, pos.y), (x, y), "cursor on the `r` of `repo`");
    assert!(
        !buf[(x, y)]
            .modifier
            .contains(ratatui::style::Modifier::REVERSED),
        "no fake cursor cell"
    );
    assert_snapshot!(format!(
        "cursor: ({}, {})\n{}",
        pos.x,
        pos.y,
        terminal.backend()
    ));
}
