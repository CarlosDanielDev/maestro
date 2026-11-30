//! The PRD screen at wide size: the doc strip and the sections (#1270).

use chrono::Utc;

use super::log_drawer::{draw, log_app};
use crate::prd::model::Prd;
use crate::tui::app::TuiMode;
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
