//! #1257: the status bar as `ui::draw` shows it, fed from a real App.

use crate::tui::app::TuiDataEvent;
use crate::tui::snapshot_tests::{promote, test_terminal};
use crate::tui::{make_test_app, ui};
use crate::updater::ReleaseInfo;

fn app(name: &str) -> crate::tui::app::App {
    let mut app = make_test_app(name);
    app.show_mascot = false;
    app.spinner_tick = 0;
    app.gh_auth_ok = true;
    app.no_splash = true;
    app
}

fn screen(app: &mut crate::tui::app::App) -> String {
    let mut t = test_terminal();
    t.draw(|f| ui::draw(f, app)).unwrap();
    format!("{}", t.backend())
}

fn top_row(app: &mut crate::tui::app::App) -> String {
    screen(app).lines().next().unwrap_or_default().to_string()
}

#[test]
fn status_bar_untrusted_follows_app() {
    let mut app = app("status-bar-untrusted");
    app.workspace_trusted = false;
    let row = top_row(&mut app);
    assert!(
        row.contains("UNTRUSTED"),
        "untrusted run must say so: {row}"
    );

    app.workspace_trusted = true;
    let row = top_row(&mut app);
    assert!(
        !row.contains("UNTRUSTED"),
        "trusted run shows no chip: {row}"
    );
}

#[test]
fn status_bar_shows_bypass_chip_from_app() {
    let mut app = app("status-bar-bypass");
    app.bypass_active = true;
    let out = screen(&mut app);
    let row = out.lines().next().unwrap_or_default();
    assert!(row.contains("▲ BYPASS"), "{row}");
    assert_eq!(out.matches("BYPASS").count(), 1, "one bypass chip: {out}");
}

#[test]
fn update_notice_single_place() {
    let mut app = app("status-bar-update");
    app.show_activity_log = true;
    app.handle_data_event(TuiDataEvent::VersionCheckResult(Some(ReleaseInfo {
        tag: "v9.8.7".to_string(),
        version: "9.8.7".to_string(),
        download_url: "https://github.com/CarlosDanielDev/maestro/releases/download/v9.8.7/x"
            .to_string(),
    })));
    let out = screen(&mut app);
    assert_eq!(
        out.matches("9.8.7").count(),
        1,
        "the update notice must appear exactly once: {out}"
    );
    let row = out.lines().next().unwrap_or_default();
    assert!(row.contains("↑ 9.8.7 u"), "the one place is the bar: {row}");
}

#[test]
fn status_bar_shows_continuous_progress_from_app() {
    let mut app = app("status-bar-continuous");
    let mut run = crate::continuous::ContinuousModeState::new();
    run.on_issue_completed(1);
    run.on_issue_completed(2);
    app.continuous_mode = Some(run);
    let row = top_row(&mut app);
    assert!(row.contains("CONTINUOUS: 2/2 done"), "{row}");
}

/// #1267: an update the user can start now: `↑ <version> u`.
#[test]
fn update_chip_available() {
    let mut app = app("update-chip-available");
    app.upgrade_state = crate::updater::UpgradeState::Available(release("9.8.7"));
    let out = screen(&mut app);
    let row = out.lines().next().unwrap_or_default();
    assert!(row.contains("↑ 9.8.7 u"), "{row}");
    insta::assert_snapshot!(out);
}

/// #1267: `u` pressed while agents run: the chip says it waits for them.
#[test]
fn update_chip_queued() {
    use crate::session::types::SessionStatus;
    use crate::tui::snapshot_tests::make_session;
    let mut app = app("update-chip-queued");
    for issue in [11, 12, 13] {
        app.pool
            .enqueue(make_session(SessionStatus::Running, Some(issue)));
    }
    promote(&mut app);
    app.upgrade_state = crate::updater::UpgradeState::Queued(release("9.8.7"));
    let out = screen(&mut app);
    let row = out.lines().next().unwrap_or_default();
    assert!(row.contains("↑ queued · after 3 agents"), "{row}");
    insta::assert_snapshot!(out);
}

/// #1489: at 80 columns the queued chip keeps its place; left segments
/// (TurboQuant, then budget) drop before it.
#[test]
fn status_bar_queued_upgrade_80x24() {
    use crate::session::types::SessionStatus;
    use crate::tui::snapshot_tests::make_session;
    let mut app = app("status-bar-queued-upgrade-80x24");
    for issue in [11, 12, 13] {
        app.pool
            .enqueue(make_session(SessionStatus::Running, Some(issue)));
    }
    promote(&mut app);
    app.upgrade_state = crate::updater::UpgradeState::Queued(release("9.8.7"));
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    t.draw(|f| ui::draw(f, &mut app)).unwrap();
    let out = format!("{}", t.backend());
    let row = out.lines().next().unwrap_or_default();
    assert!(row.contains("↑ queued · after 3 agents"), "{row}");
    insta::assert_snapshot!(out);
}

/// #1694: a candidate that fails `--version` reaches the user as one line.
#[test]
fn updater_failed_smoke_message() {
    let mut app = app("status-bar-failed-smoke");
    let err = crate::updater::error::UpdateError::SmokeTestFailed {
        reason: "version 'GLIBC_2.43' not found".to_string(),
    };
    app.handle_data_event(TuiDataEvent::UpgradeResult(Err(err.to_string())));
    let out = screen(&mut app);
    let rows: Vec<&str> = out
        .lines()
        .filter(|l| l.contains("failed to start"))
        .collect();
    assert_eq!(rows.len(), 1, "one line names the failure: {out}");
    assert!(rows[0].contains("Upgrade failed"), "{}", rows[0]);
    assert!(rows[0].contains("current version kept"), "{}", rows[0]);
}

fn release(version: &str) -> ReleaseInfo {
    ReleaseInfo {
        tag: format!("v{version}"),
        version: version.to_string(),
        download_url: format!(
            "https://github.com/CarlosDanielDev/maestro/releases/download/v{version}/x"
        ),
    }
}
