//! #1493: while the budget locks the launch dialog, `b` lands on
//! Settings › Budget from both host screens, never types into the
//! Instructions field, and the footer lists only keys that act.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use super::log_drawer::{draw, log_app};
use super::milestone_run_plan::milestone_app;
use crate::tui::app::{App, TuiMode};
use crate::tui::input_handler::handle_key;
use crate::tui::screens::settings::SettingsTab;

async fn press(app: &mut App, code: KeyCode) {
    handle_key(app, KeyEvent::new(code, KeyModifiers::NONE)).await;
    let _ = draw(app, 80, 24);
}

/// Over the $1.00 cap: the pre-spawn gate projects a Block.
fn lock(app: &mut App) {
    app.config = Some(
        toml::from_str(concat!(
            "[project]\nrepo = \"owner/repo\"\nbase_branch = \"main\"\n",
            "[sessions]\n",
            "[budget]\nper_session_usd = 0.5\ntotal_usd = 1.0\nalert_threshold_pct = 80\n",
            "[github]\n",
            "[notifications]\nslack_webhook_url = \"\"\n",
        ))
        .expect("config parses"),
    );
    app.total_cost = 1.2;
}

fn issues_app() -> App {
    let mut app = log_app(TuiMode::IssueBrowser);
    lock(&mut app);
    app.screen_state
        .issue_browser_screen
        .as_mut()
        .expect("issue browser screen")
        .open_launch_overlay_for_selected();
    let _ = draw(&mut app, 80, 24);
    app
}

fn queue_app() -> App {
    let mut app = milestone_app();
    app.total_cost = 51.0;
    app
}

fn footer(t: &Terminal<TestBackend>) -> String {
    let buf = t.backend().buffer();
    let y = buf.area.height - 1;
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

fn assert_on_budget_tab(app: &App) {
    assert_eq!(app.tui_mode, TuiMode::Settings);
    let settings = app.screen_state.settings_screen.as_ref().expect("settings");
    assert_eq!(settings.active_tab(), SettingsTab::Budget);
}

#[tokio::test]
async fn issues_b_lands_on_the_budget_tab() {
    let mut app = issues_app();
    press(&mut app, KeyCode::Tab).await; // Instructions -> Mode
    press(&mut app, KeyCode::Char('b')).await;
    assert_on_budget_tab(&app);
}

#[tokio::test]
async fn run_queue_b_lands_on_the_budget_tab() {
    let mut app = queue_app();
    press(&mut app, KeyCode::Char('R')).await;
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Tab).await;
    press(&mut app, KeyCode::Char('b')).await;
    assert_on_budget_tab(&app);
}

/// In the Instructions field `b` is a letter, not the fix key.
#[tokio::test]
async fn b_types_in_the_instructions_field() {
    let mut app = issues_app();
    for c in "bab".chars() {
        press(&mut app, KeyCode::Char(c)).await;
    }
    assert_eq!(app.tui_mode, TuiMode::IssueBrowser, "no Settings push");
    let dialog = app
        .screen_state
        .issue_browser_screen
        .as_ref()
        .and_then(|s| s.launch_dialog.as_ref())
        .expect("dialog open");
    assert_eq!(dialog.editor_text(), "bab");
}

/// A locked dialog lists no dead key, and `b Fix budget` survives 80 cols.
#[tokio::test]
async fn locked_footer_lists_only_keys_that_act() {
    let mut app = issues_app();
    press(&mut app, KeyCode::Tab).await;
    let t = draw(&mut app, 80, 24);
    let row = footer(&t);
    assert!(row.contains("b Fix budget"), "{row}");
    assert!(!row.contains("Launch"), "launch is locked: {row}");
    assert_snapshot!(t.backend());
}
