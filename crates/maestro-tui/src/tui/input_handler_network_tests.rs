//! #1491: the palette `network` entry opens the Network diagnostics screen
//! (a crumb screen, Esc goes back), not the old "not built yet" toast.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::handle_key;
use crate::tui::app::TuiMode;

async fn press(app: &mut crate::tui::app::App, code: KeyCode, mods: KeyModifiers) {
    handle_key(app, KeyEvent::new(code, mods)).await;
}

#[tokio::test]
async fn network_palette_opens_view() {
    let mut app = crate::tui::make_test_app("maestro-network-palette-test");
    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    for c in "network".chars() {
        press(&mut app, KeyCode::Char(c), KeyModifiers::NONE).await;
    }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE).await;

    assert_eq!(app.tui_mode, TuiMode::Network);
    assert!(
        app.screen_state.network_screen.is_some(),
        "the mode alone is not the view: the screen must be built too"
    );
}
