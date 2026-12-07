//! #1697: F-keys are per screen (`mode_hints::build_fkeys`). The README
//! names the screens for each F-key, and the Home footer shows no F-key
//! that does nothing on Home.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::handle_key;
use crate::tui::app::{SessionView, TuiMode};
use crate::tui::navigation::keymap::mode_keymap;

const README: &str = include_str!("../../../../README.md");

/// The README feature line about F-keys.
fn readme_fkey_line() -> &'static str {
    README
        .lines()
        .find(|l| l.starts_with("- F-keys"))
        .expect("README has a `- F-keys ...` feature line")
}

/// The F-keys the README lists after `<screens>:`, up to the next `.`.
fn readme_keys_for(line: &str, screens: &str) -> Vec<String> {
    let start = line
        .find(&format!("{screens}:"))
        .unwrap_or_else(|| panic!("README F-key line names `{screens}:`\n{line}"));
    let rest = &line[start + screens.len() + 1..];
    let end = rest.find('.').unwrap_or(rest.len());
    rest[..end]
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() > 1 && w.starts_with('F') && w[1..].bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

/// The F-keys `mode_keymap` binds in `mode` (`^X` is not an F-key).
fn bound_fkeys(mode: TuiMode) -> Vec<String> {
    mode_keymap(mode, None, &[], false)
        .fkeys
        .iter()
        .filter(|f| f.key.starts_with('F'))
        .map(|f| f.key.to_string())
        .collect()
}

#[test]
fn readme_fkeys_scoped() {
    let line = readme_fkey_line();
    assert!(
        !line.contains("status bar"),
        "no F-key bar is drawn; the README must not promise one\n{line}"
    );
    let detail = TuiMode::Session {
        id: uuid::Uuid::nil(),
        view: SessionView::Detail,
    };
    for (screens, mode) in [
        ("Session detail", detail),
        ("Dashboard and Dependencies", TuiMode::Dashboard),
        ("Dashboard and Dependencies", TuiMode::DependencyGraph),
        ("Home and every other screen", TuiMode::Landing),
    ] {
        assert_eq!(
            readme_keys_for(line, screens),
            bound_fkeys(mode),
            "README F-keys for `{screens}` differ from {mode:?}"
        );
    }
}

/// The footer row of a full `ui::draw` at 80x24.
fn footer_80x24(app: &mut crate::tui::app::App) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    t.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    let out = format!("{}", t.backend());
    out.lines().last().unwrap_or_default().to_string()
}

/// Every F-key the Home footer shows does something when pressed on Home;
/// F2 and F4 (the issue's keys) do nothing on Home, so they are not shown.
#[tokio::test]
async fn home_footer_lists_only_working_fkeys() {
    for n in 1..=12u8 {
        let label = format!("F{n}");
        let mut app = crate::tui::make_test_app("fkey-scope-1697");
        app.tui_mode = TuiMode::Landing;
        let footer = footer_80x24(&mut app);
        let shown = footer
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == label);
        handle_key(&mut app, KeyEvent::new(KeyCode::F(n), KeyModifiers::NONE)).await;
        let acted = app.tui_mode != TuiMode::Landing || app.help_state.is_some();
        if shown {
            assert!(
                acted,
                "Home footer shows {label}, but it does nothing on Home\n{footer}"
            );
        }
        if n == 2 || n == 4 {
            assert!(
                !acted,
                "{label} now acts on Home; update this test and the README"
            );
            assert!(
                !shown,
                "Home footer shows {label}, which does nothing on Home\n{footer}"
            );
        }
    }
}
