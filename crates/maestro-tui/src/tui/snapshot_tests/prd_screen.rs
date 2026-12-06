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

/// The new-goal row shows the real cursor: after Left it sits inside the
/// text, not after it (#972). The snapshot carries the cursor position.
#[test]
fn prd_goal_edit_cursor_mid_string() {
    use crate::tui::screens::prd::{EditTarget, PrdPane, PrdSection};
    use crate::tui::widgets::input::{Input, InputConfig};
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

    let mut app = log_app(TuiMode::Prd);
    let mut prd = Prd::new();
    prd.add_goal("Ship the TUI redesign");
    app.prd = Some(prd);
    let mut buffer = Input::single_line(InputConfig::new());
    buffer.set_text("Keep saves visible");
    for _ in 0..3 {
        buffer.input(Event::Key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)));
    }
    let mut screen = PrdScreen::new();
    screen.focus = PrdSection::Goals;
    screen.pane = PrdPane::Content;
    screen.edit = Some(EditTarget::NewGoal { buffer });
    app.screen_state.prd_screen = Some(screen);

    let mut terminal = draw(&mut app, 120, 30);
    let pos = terminal.get_cursor_position().expect("cursor");
    let out = format!("{}", terminal.backend());
    assert!(!out.contains("visible_"), "no fake end cursor:\n{out}");
    let (y, line) = out
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("+ Keep saves visible"))
        .expect("edit row");
    // TestBackend wraps each row in quotes: drop the leading `"`.
    let x = line[..line.find("ble").expect("ble")].chars().count() - 1;
    assert_eq!(
        (pos.x as usize, pos.y as usize),
        (x, y),
        "cursor before `ble`"
    );
    insta::assert_snapshot!(
        "prd_goal_edit_cursor_mid_string",
        format!("cursor: ({}, {})\n{}", pos.x, pos.y, terminal.backend())
    );
}
