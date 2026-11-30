//! The PRD screen at wide size: the doc strip and the sections (#1270).

use chrono::Utc;

use super::log_drawer::{draw, log_app};
use crate::prd::model::Prd;
use crate::tui::app::TuiMode;
use crate::tui::ds::armed::ArmedEnter;
use crate::tui::screens::prd::PrdScreen;

#[test]
fn prd_wide() {
    let mut app = log_app(TuiMode::Prd);
    let mut prd = Prd::new();
    prd.vision =
        "Tell engineers and product people what maestro builds, for whom, and why it exists."
            .into();
    prd.add_goal("Ship the TUI redesign");
    prd.add_goal("Keep saves visible");
    prd.non_goals.push("No hosted service".into());
    prd.synced_at = Some(Utc::now());
    app.prd = Some(prd);
    app.screen_state.prd_screen = Some(PrdScreen::new());

    let terminal = draw(&mut app, 168, 42);
    let out = format!("{}", terminal.backend());
    assert!(out.contains(".maestro/prd.toml"), "doc strip file:\n{out}");
    assert!(out.contains("3/6 complete"), "doc strip count:\n{out}");
    assert!(out.contains("Non-Goals"), "sections list:\n{out}");
    insta::assert_snapshot!("prd_wide", terminal.backend());
}

/// Export over a file maestro did not write: the armed bar must name the
/// local file, never GitHub (#1270).
#[test]
fn prd_export_ready_bar_names_prd_md() {
    let mut app = log_app(TuiMode::Prd);
    app.prd = Some(Prd::new());
    let mut screen = PrdScreen::new();
    screen.export_confirm = Some(ArmedEnter::new());
    app.screen_state.prd_screen = Some(screen);

    let terminal = draw(&mut app, 168, 42);
    let out = format!("{}", terminal.backend());
    assert!(out.contains("Write to PRD.md"), "armed export bar:\n{out}");
    assert!(!out.contains("Write to GitHub"), "armed export bar:\n{out}");
    insta::assert_snapshot!("prd_export_ready", terminal.backend());
}

/// Before the first Enter the footer must offer the arm step, not the
/// second-press step (#1270).
#[test]
fn prd_export_footer_asks_first_enter_before_arming() {
    let mut app = log_app(TuiMode::Prd);
    app.prd = Some(Prd::new());
    let mut screen = PrdScreen::new();
    screen.export_confirm = Some(ArmedEnter::new());
    app.screen_state.prd_screen = Some(screen);

    let terminal = draw(&mut app, 168, 42);
    let out = format!("{}", terminal.backend());
    assert!(
        !out.contains("again within 3s"),
        "footer before arming:\n{out}"
    );
}

/// After the first Enter the export is armed: the footer must ask for the
/// second Enter within 3s (#1270).
#[test]
fn prd_export_footer_asks_second_enter_when_armed() {
    let mut app = log_app(TuiMode::Prd);
    app.prd = Some(Prd::new());
    let mut armed = ArmedEnter::new();
    armed.on_enter(std::time::Instant::now());
    let mut screen = PrdScreen::new();
    screen.export_confirm = Some(armed);
    app.screen_state.prd_screen = Some(screen);

    let terminal = draw(&mut app, 168, 42);
    let out = format!("{}", terminal.backend());
    assert!(out.contains("again within 3s"), "footer when armed:\n{out}");
    assert!(!out.contains("⏎ to arm"), "footer when armed:\n{out}");
}
