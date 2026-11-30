//! The shell rows of `ui::draw` (#1258): TabBar on the seven top-level
//! screens, CrumbBar inside flows, and one footer of key hints that always
//! ends with the quit hint (`ds::key_hints::QUIT`).

use insta::assert_snapshot;
use ratatui::style::Modifier;
use ratatui::{Terminal, backend::TestBackend};

use crate::tui::app::{App, TuiMode};
use crate::tui::input_handler::handle_key;
use crate::tui::screens::IssueWizardScreen;
use crate::tui::screens::home::{HomeScreen, ProjectInfo};
use crate::tui::{make_test_app, ui};

fn shell_app(mode: TuiMode) -> App {
    let mut app = make_test_app("shell-bars");
    app.show_mascot = false;
    app.show_activity_log = false;
    app.spinner_tick = 0;
    app.gh_auth_ok = true;
    app.bypass_active = false;
    app.no_splash = true;
    app.status_bar_marquee = crate::tui::marquee::MarqueeState::new();
    app.status_bar_marquee_fingerprint = 0;
    app.resource_monitor = Box::new(crate::system::monitor::MockResourceMonitor::new(
        22 * 1024 * 1024,
        16 * 1024 * 1024 * 1024,
    ));
    app.screen_state.home_screen = Some(HomeScreen::new(
        ProjectInfo {
            repo: "owner/repo".to_string(),
            branch: "main".to_string(),
            username: Some("carlos".to_string()),
        },
        vec![],
        vec![],
    ));
    app.screen_state.issue_wizard_screen = Some(IssueWizardScreen::new());
    app.tui_mode = mode;
    app
}

fn draw(app: &mut App, w: u16, h: u16) -> Terminal<TestBackend> {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| ui::draw(f, app)).unwrap();
    t
}

/// The pinned quit hint as drawn, read from the const (#1260 changes it).
fn quit_hint() -> String {
    let (key, label) = crate::tui::ds::key_hints::QUIT;
    format!("{key} {label}")
}

fn row_text(t: &Terminal<TestBackend>, y: u16) -> String {
    let buf = t.backend().buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

fn find_row(t: &Terminal<TestBackend>, needle: &str) -> Option<u16> {
    (0..t.backend().buffer().area.height).find(|y| row_text(t, *y).contains(needle))
}

#[test]
fn tab_bar_active_dashboard() {
    let mut app = shell_app(TuiMode::Dashboard);
    let t = draw(&mut app, 80, 24);
    let y = find_row(&t, "2 Dashboard").expect("tab bar row");
    let row = row_text(&t, y);
    for tab in [
        "1 Home",
        "3 Issues",
        "4 Milestones",
        "5 Roadmap",
        "6 Stats",
        "7 PRD",
    ] {
        assert!(row.contains(tab), "{tab} missing from {row:?}");
    }
    let buf = t.backend().buffer();
    let x = row.find("2 Dashboard").unwrap();
    let x = row[..x].chars().count() as u16;
    assert!(
        buf[(x, y)].modifier.contains(Modifier::REVERSED),
        "active tab is reversed"
    );
    assert!(
        !buf[(x - 9, y)].modifier.contains(Modifier::REVERSED),
        "Home tab is not reversed"
    );
    assert_snapshot!(t.backend());
}

#[test]
fn issue_wizard_shows_crumb_bar_not_tab_bar() {
    let mut app = shell_app(TuiMode::IssueWizard);
    app.nav_stack.push(TuiMode::Landing);
    let t = draw(&mut app, 80, 24);
    let out = format!("{}", t.backend());
    assert!(out.contains("Home › New issue"), "crumb bar:\n{out}");
    assert!(!out.contains("2 Dashboard"), "no tab bar in a flow:\n{out}");
    assert_snapshot!(t.backend());
}

fn key(code: crossterm::event::KeyCode) -> crossterm::event::KeyEvent {
    crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE)
}

async fn type_chars(app: &mut App, text: &str) {
    for c in text.chars() {
        handle_key(app, key(crossterm::event::KeyCode::Char(c))).await;
    }
}

/// #1492: a typed draft shows `● unsaved draft` in the CrumbBar's state slot
/// while `Esc back  ? help` stays visible. Owner decision (2026-11-29):
/// nothing saves the draft yet, so the slot must not claim it did. Keys are
/// typed through `handle_key`, at 80x24 and one wider size.
#[tokio::test]
async fn crumb_bar_shows_unsaved_draft_in_issue_wizard() {
    for (w, h) in [(80u16, 24u16), (100, 24)] {
        let mut app = shell_app(TuiMode::IssueWizard);
        app.nav_stack.push(TuiMode::Landing);
        type_chars(&mut app, "abc").await;
        let t = draw(&mut app, w, h);
        let out = format!("{}", t.backend());
        assert!(
            out.contains("● unsaved draft"),
            "{w} cols crumb bar:\n{out}"
        );
        assert!(out.contains("? help"), "{w} cols help hint:\n{out}");
        assert!(out.contains("Esc back"), "{w} cols back hint:\n{out}");
        if w == 80 {
            assert_snapshot!(t.backend());
        }
    }
}

/// The slot tracks the draft: clearing every field removes it again.
#[tokio::test]
async fn crumb_bar_draft_slot_clears_when_fields_cleared() {
    let mut app = shell_app(TuiMode::IssueWizard);
    app.nav_stack.push(TuiMode::Landing);
    type_chars(&mut app, "abc").await;
    let t = draw(&mut app, 80, 24);
    assert!(
        format!("{}", t.backend()).contains("● unsaved draft"),
        "typed draft shows the slot:\n{}",
        t.backend()
    );
    for _ in 0..3 {
        handle_key(&mut app, key(crossterm::event::KeyCode::Backspace)).await;
    }
    let t = draw(&mut app, 80, 24);
    let out = format!("{}", t.backend());
    assert!(!out.contains("● unsaved draft"), "cleared draft:\n{out}");
    // Clearing the field must not close the wizard: the crumb row survives.
    assert!(
        out.contains("Home › New issue"),
        "wizard still open after clearing:\n{out}"
    );
    assert!(out.contains("? help"), "help hint:\n{out}");
}

/// Closing the wizard drops the draft; a fresh wizard opens without the slot.
#[tokio::test]
async fn crumb_bar_draft_slot_gone_after_wizard_closed_and_reopened() {
    let mut app = shell_app(TuiMode::Landing);
    app.screen_state.landing_screen = Some(crate::tui::screens::LandingScreen::new());
    handle_key(&mut app, key(crossterm::event::KeyCode::Char('i'))).await;
    type_chars(&mut app, "abc").await;
    let t = draw(&mut app, 80, 24);
    assert!(
        format!("{}", t.backend()).contains("● unsaved draft"),
        "typed draft shows the slot:\n{}",
        t.backend()
    );
    // Esc arms, Esc again closes and drops the draft.
    handle_key(&mut app, key(crossterm::event::KeyCode::Esc)).await;
    handle_key(&mut app, key(crossterm::event::KeyCode::Esc)).await;
    let t = draw(&mut app, 80, 24);
    let out = format!("{}", t.backend());
    assert!(!out.contains("● unsaved draft"), "closed wizard:\n{out}");
    // Reopen through the landing shortcut: a fresh wizard, no stale slot.
    handle_key(&mut app, key(crossterm::event::KeyCode::Char('i'))).await;
    let t = draw(&mut app, 80, 24);
    let out = format!("{}", t.backend());
    assert!(out.contains("Home › New issue"), "wizard reopened:\n{out}");
    assert!(!out.contains("● unsaved draft"), "fresh wizard:\n{out}");
    assert!(out.contains("? help"), "help hint:\n{out}");
}

#[test]
fn footer_pins_quit() {
    for mode in [TuiMode::Dashboard, TuiMode::IssueWizard, TuiMode::Dashboard] {
        for w in [80u16, 100, 150] {
            let mut app = shell_app(mode);
            let t = draw(&mut app, w, 24);
            let last = row_text(&t, 23);
            assert!(
                last.trim_end().ends_with(&quit_hint()),
                "{mode:?} at {w} cols: footer {last:?}"
            );
        }
    }
}

#[test]
fn quit_dialog_footer_has_no_quit_pin() {
    let mut app = shell_app(TuiMode::ConfirmExit);
    app.nav_stack.push(TuiMode::Dashboard);
    let t = draw(&mut app, 100, 24);
    assert!(!row_text(&t, 23).contains(&quit_hint()));
}
