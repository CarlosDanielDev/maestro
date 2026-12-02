use super::*;
use crate::tui::navigation::InputMode;
use crate::tui::screens::test_helpers::key_event;
use crate::tui::screens::{Screen, ScreenAction};
use crossterm::event::KeyCode;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_000_000)
}

fn pool_row(title: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        kind: FleetKind::Managed,
        source: FleetSource::Pool {
            session_id: Uuid::new_v4(),
        },
        repo: "maestro".to_string(),
        title: title.to_string(),
        status: "running".to_string(),
        cwd: None,
        provider: None,
        last_active: Some(now() - Duration::from_secs(age_secs)),
    }
}

fn external_row(title: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        kind: FleetKind::External,
        source: FleetSource::Transcript {
            agent_session_id: format!("ext-{title}"),
        },
        repo: "api-service".to_string(),
        title: title.to_string(),
        status: "external".to_string(),
        cwd: Some(PathBuf::from("/home/dev/api-service")),
        provider: None,
        last_active: Some(now() - Duration::from_secs(age_secs)),
    }
}

fn press(screen: &mut FleetBoardScreen, code: KeyCode) -> ScreenAction {
    screen.handle_input(&key_event(code), InputMode::Insert)
}

fn type_text(screen: &mut FleetBoardScreen, text: &str) {
    for c in text.chars() {
        press(screen, KeyCode::Char(c));
    }
}

fn visible_titles(screen: &FleetBoardScreen) -> Vec<String> {
    screen
        .filtered_rows()
        .iter()
        .map(|r| r.title.clone())
        .collect()
}

#[test]
fn tab_toggles_between_activity_and_stale_first_order() {
    let mut screen = FleetBoardScreen::new(vec![pool_row("old", 500), pool_row("fresh", 5)], now());
    assert_eq!(visible_titles(&screen), ["fresh", "old"]);

    press(&mut screen, KeyCode::Tab);
    assert_eq!(screen.sort(), FleetSort::StaleFirst);
    assert_eq!(visible_titles(&screen), ["old", "fresh"]);

    press(&mut screen, KeyCode::Tab);
    assert_eq!(visible_titles(&screen), ["fresh", "old"]);
}

#[test]
fn enter_on_pool_row_asks_to_open_that_session() {
    let row = pool_row("managed work", 10);
    let FleetSource::Pool { session_id } = row.source else {
        unreachable!("pool_row builds a pool source");
    };
    let mut screen = FleetBoardScreen::new(vec![row], now());

    let action = press(&mut screen, KeyCode::Enter);

    assert_eq!(action, ScreenAction::OpenFleetRow { session_id });
}

/// Enter on a stale external row opens the adopt confirm, like the picker.
/// It adopts nothing: `y` is the only key that adopts.
#[test]
fn enter_on_stale_external_row_opens_the_confirm() {
    let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 86_400)], now());

    let action = press(&mut screen, KeyCode::Enter);

    assert_eq!(action, ScreenAction::None);
    assert!(screen.confirm_pending());
}

/// `y` after Enter on a stale row adopts it with the picker's fields.
#[test]
fn y_on_stale_confirm_adopts_the_row() {
    let row = external_row("ext work", 86_400);
    let FleetSource::Transcript { agent_session_id } = row.source.clone() else {
        unreachable!("external_row builds a transcript source");
    };
    let mut screen = FleetBoardScreen::new(vec![row], now());
    press(&mut screen, KeyCode::Enter);

    let action = press(&mut screen, KeyCode::Char('y'));

    assert_eq!(
        action,
        ScreenAction::AdoptSession {
            agent_session_id,
            cwd: PathBuf::from("/home/dev/api-service"),
            title: Some("ext work".to_string()),
        }
    );
    assert!(!screen.confirm_pending());
}

/// Every key except plain `y`/`Y` cancels the stale confirm without adopting.
/// Ctrl+y and Alt+y are chords, so they cancel too.
#[test]
fn other_keys_cancel_the_stale_confirm() {
    use crossterm::event::{Event, KeyEvent, KeyModifiers};

    let keys = [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Enter, KeyModifiers::NONE),
        (KeyCode::Char('n'), KeyModifiers::NONE),
        (KeyCode::Char('y'), KeyModifiers::CONTROL),
        (KeyCode::Char('y'), KeyModifiers::ALT),
    ];
    for (code, mods) in keys {
        let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 86_400)], now());
        press(&mut screen, KeyCode::Enter);
        assert!(screen.confirm_pending(), "Enter opens the confirm first");

        let action = screen.handle_input(&Event::Key(KeyEvent::new(code, mods)), InputMode::Insert);

        assert_eq!(
            action,
            ScreenAction::None,
            "{code:?}+{mods:?} must not adopt"
        );
        assert!(
            !screen.confirm_pending(),
            "{code:?}+{mods:?} closes the confirm"
        );
    }
}

/// The footer names the confirm keys only while the confirm is open.
#[test]
fn fleet_board_footer_follows_confirm_state() {
    let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 86_400)], now());
    let closed = screen.footer_hints();
    assert!(!closed.contains(&("y", "Adopt")), "no confirm, no y hint");

    press(&mut screen, KeyCode::Enter);

    assert_eq!(
        screen.footer_hints(),
        vec![("y", "Adopt"), ("Esc", "Cancel")]
    );
}

/// A live external row must not adopt on Enter: it opens the confirm modal.
#[test]
fn enter_on_live_external_row_opens_the_confirm_and_adopts_nothing() {
    let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 10)], now());

    assert_eq!(press(&mut screen, KeyCode::Enter), ScreenAction::None);
    assert!(screen.confirm_pending());
}

#[test]
fn typing_filters_and_esc_clears_the_filter_before_leaving() {
    let mut screen = FleetBoardScreen::new(
        vec![pool_row("docs pass", 10), external_row("add auth", 20)],
        now(),
    );

    type_text(&mut screen, "auth");
    assert_eq!(visible_titles(&screen), ["add auth"]);

    assert_eq!(press(&mut screen, KeyCode::Esc), ScreenAction::None);
    assert_eq!(
        visible_titles(&screen).len(),
        2,
        "first Esc clears the filter"
    );

    assert_eq!(press(&mut screen, KeyCode::Esc), ScreenAction::Pop);
}

#[test]
fn next_key_clears_a_stale_status_line() {
    let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 10)], now());
    screen.set_status("adoption refused".to_string());
    assert!(screen.status().is_some());

    press(&mut screen, KeyCode::Down);

    assert!(screen.status().is_none());
}

/// The board's own confirm call site: Ctrl+y and Alt+y on a live row cancel.
#[test]
fn ctrl_and_alt_y_on_the_live_confirm_do_not_adopt() {
    use crossterm::event::{Event, KeyEvent, KeyModifiers};

    for mods in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        let mut screen = FleetBoardScreen::new(vec![external_row("ext work", 10)], now());
        press(&mut screen, KeyCode::Enter);
        assert!(screen.confirm_pending(), "Enter opens the confirm first");

        let chord = Event::Key(KeyEvent::new(KeyCode::Char('y'), mods));
        let action = screen.handle_input(&chord, InputMode::Insert);

        assert_eq!(action, ScreenAction::None, "{mods:?}+y must not adopt");
        assert!(!screen.confirm_pending(), "{mods:?}+y closes the confirm");
    }
}

/// Ctrl and Alt chords are commands, not filter text. Shift still types.
#[test]
fn ctrl_and_alt_letters_do_not_enter_the_filter() {
    use crossterm::event::{Event, KeyEvent, KeyModifiers};

    let mut screen = FleetBoardScreen::new(vec![pool_row("docs pass", 10)], now());
    for mods in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        let chord = Event::Key(KeyEvent::new(KeyCode::Char('x'), mods));
        screen.handle_input(&chord, InputMode::Insert);
    }
    assert!(screen.filter.is_empty(), "got {:?}", screen.filter.text());

    let shifted = Event::Key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT));
    screen.handle_input(&shifted, InputMode::Insert);
    assert_eq!(screen.filter.text(), "D");
}

fn row_in(title: &str, repo: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        repo: repo.to_string(),
        ..pool_row(title, age_secs)
    }
}

/// The board drawn at 110x14, as text.
fn render_text(screen: &mut FleetBoardScreen) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    let mut terminal = Terminal::new(TestBackend::new(110, 14)).unwrap();
    let theme = crate::tui::theme::Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    format!("{}", terminal.backend())
}

fn visible_repos(screen: &FleetBoardScreen) -> Vec<String> {
    screen
        .filtered_rows()
        .iter()
        .map(|r| r.repo.clone())
        .collect()
}

/// Rows group by project, the current repo's group first. The other groups
/// keep the order of their newest row.
#[test]
fn fleet_groups_current_repo_first() {
    let rows = vec![
        row_in("docs", "api-service", 5),
        row_in("core fix", "maestro", 900),
        row_in("api fix", "api-service", 50),
        row_in("ui tweak", "maestro", 300),
    ];

    let screen = FleetBoardScreen::new(rows.clone(), now()).with_current_repo("maestro");
    assert_eq!(
        visible_repos(&screen),
        ["maestro", "maestro", "api-service", "api-service"]
    );
    assert_eq!(
        visible_titles(&screen),
        ["ui tweak", "core fix", "docs", "api fix"]
    );

    // Without a current repo, the group of the newest row leads.
    let plain = FleetBoardScreen::new(rows, now());
    assert_eq!(
        visible_repos(&plain),
        ["api-service", "api-service", "maestro", "maestro"]
    );
}

/// A snapshot that re-sorts the list keeps the cursor on the same row.
#[test]
fn fleet_scan_keeps_the_cursor_on_its_row() {
    // Clone the same rows into each snapshot: a real scan keeps session ids.
    let first = pool_row("first", 900);
    let second = pool_row("second", 5);
    let newest = row_in("newest", "maestro", 1);
    let mut board = FleetBoardScreen::scanning(now(), "maestro", 2);
    board.apply_scan_rows(2, vec![first.clone(), second.clone()]);
    press(&mut board, KeyCode::Down);
    assert_eq!(
        board.selected_row().map(|r| r.title.clone()).as_deref(),
        Some("first")
    );

    board.apply_scan_rows(2, vec![first, second, newest]);
    assert_eq!(
        board.selected_row().map(|r| r.title.clone()).as_deref(),
        Some("first"),
        "the cursor must stay on its row"
    );
}

/// A scan streams: the board starts with the pool rows, takes each later
/// snapshot of the same scan, and ends the scanning header at the end. A
/// snapshot from another scan is dropped.
#[test]
fn fleet_scan_streams_rows() {
    let mut board = FleetBoardScreen::scanning(now(), "maestro", 7);
    assert!(render_text(&mut board).contains("Scanning"));

    board.apply_scan_rows(7, vec![pool_row("pool first", 5)]);
    assert_eq!(visible_titles(&board), ["pool first"]);

    board.apply_scan_rows(
        7,
        vec![pool_row("pool first", 5), external_row("from disk", 10)],
    );
    assert_eq!(visible_titles(&board).len(), 2);

    board.apply_scan_rows(6, Vec::new());
    assert_eq!(
        visible_titles(&board).len(),
        2,
        "stale scan must be dropped"
    );

    board.finish_scan(7);
    assert!(!render_text(&mut board).contains("Scanning"));
}

/// The worker sends its rows and then `Done`, and nothing else, for a machine
/// with no `HOME`.
#[test]
fn fleet_scan_worker_reports_done_after_rows() {
    use crate::tui::app::TuiDataEvent;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    super::scan::run_scan(tx, 3, Vec::new(), "maestro".to_string(), None);

    match rx.try_recv() {
        Ok(TuiDataEvent::FleetScanRows { scan_id: 3, rows }) => assert!(rows.is_empty()),
        _ => panic!("expected the first snapshot of scan 3 before anything else"),
    }
    assert!(matches!(
        rx.try_recv(),
        Ok(TuiDataEvent::FleetScanDone { scan_id: 3 })
    ));
    assert!(rx.try_recv().is_err());
}

/// Group headers take list lines. With 4 current-repo rows and 2 others, the
/// last row sits below the frame unless the scroll follows the header lines
/// too (`fit_scroll`). The test draws at 110x12, a 6-line list.
#[test]
fn fleet_selection_stays_visible_under_group_headers() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut rows: Vec<FleetRow> = (0..4)
        .map(|i| row_in(&format!("core {i}"), "maestro", 10 + i))
        .collect();
    rows.push(row_in("api a", "api-service", 50));
    rows.push(row_in("api b", "api-service", 60));
    let mut screen = FleetBoardScreen::new(rows, now()).with_current_repo("maestro");
    for _ in 0..5 {
        press(&mut screen, KeyCode::Down);
    }
    assert_eq!(
        screen.selected_row().map(|r| r.title.as_str()),
        Some("api b")
    );

    let mut terminal = Terminal::new(TestBackend::new(110, 12)).unwrap();
    let theme = crate::tui::theme::Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let frame = format!("{}", terminal.backend());
    assert!(
        frame.contains("api b"),
        "the selected row must be drawn:\n{frame}"
    );
}
