use super::*;
use crate::tui::navigation::InputMode;
use crate::tui::screens::Screen;
use crate::tui::screens::test_helpers::key_event;
use crossterm::event::KeyCode;
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;
use std::time::Duration;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
}

fn managed(title: &str, repo: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        kind: FleetKind::Managed,
        source: FleetSource::Pool {
            session_id: uuid::Uuid::nil(),
        },
        repo: repo.to_string(),
        title: title.to_string(),
        status: "running".to_string(),
        cwd: Some(PathBuf::from(format!("/home/dev/{repo}"))),
        provider: None,
        last_active: Some(now() - Duration::from_secs(age_secs)),
    }
}

fn external(title: &str, repo: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        kind: FleetKind::External,
        source: FleetSource::Transcript {
            agent_session_id: format!("ext-{repo}-{age_secs}"),
        },
        repo: repo.to_string(),
        title: title.to_string(),
        status: "external".to_string(),
        cwd: Some(PathBuf::from(format!("/home/dev/{repo}"))),
        provider: None,
        last_active: Some(now() - Duration::from_secs(age_secs)),
    }
}

fn adopted(title: &str, repo: &str, age_secs: u64) -> FleetRow {
    FleetRow {
        kind: FleetKind::Adopted,
        source: FleetSource::Pool {
            session_id: uuid::Uuid::from_u128(7),
        },
        repo: repo.to_string(),
        title: title.to_string(),
        status: "completed".to_string(),
        cwd: Some(PathBuf::from(format!("/home/dev/{repo}"))),
        provider: None,
        last_active: Some(now() - Duration::from_secs(age_secs)),
    }
}

/// One row of each kind, newest first in the default sort.
fn fixture() -> Vec<FleetRow> {
    vec![
        managed("wire the parser", "maestro", 30),
        adopted("fix parser tests", "maestro", 7_200),
        external("add auth endpoint", "api-service", 90_000),
    ]
}

fn render(screen: &mut FleetBoardScreen, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn type_text(screen: &mut FleetBoardScreen, text: &str) {
    for c in text.chars() {
        screen.handle_input(&key_event(KeyCode::Char(c)), InputMode::Insert);
    }
}

/// Quota badges (#1065): a pool row shows its provider's badge after the
/// last-active column. An external row has no provider and a pool row whose
/// provider has no map entry renders without a badge; a provider with no row
/// must not render anywhere.
#[test]
fn board_shows_quota_badge_per_provider() {
    let mut rows = fixture();
    rows[0].provider = Some("claude".to_string());
    rows[1].provider = Some("qwen".to_string());
    let mut screen = FleetBoardScreen::new(rows, now());
    screen.set_quota_badges(std::collections::BTreeMap::from([
        ("claude".to_string(), "claude 90% ↻2h30m ↓".to_string()),
        ("minimax".to_string(), "minimax no data".to_string()),
    ]));
    let rendered = render(&mut screen, 110, 12);
    insta::assert_snapshot!(rendered);
    assert!(
        !rendered.contains("minimax no data"),
        "a provider with no row must not render"
    );
    let external = rendered
        .lines()
        .find(|line| line.contains("add auth endpoint"))
        .expect("the external row is in the frame");
    assert!(
        !external.contains("claude") && !external.contains("qwen"),
        "an external row has no quota badge: {external}"
    );
}

#[test]
fn board_lists_managed_adopted_and_external_rows() {
    let mut screen = FleetBoardScreen::new(fixture(), now());
    insta::assert_snapshot!(render(&mut screen, 110, 12));
}

/// #1275: rows group by project, the current repo's group first, with a
/// header per group. The wide board shows the grouped list in full.
#[test]
fn fleet_board_wide() {
    let mut screen = FleetBoardScreen::new(fixture(), now()).with_current_repo("maestro");
    insta::assert_snapshot!(render(&mut screen, 120, 12));
}

/// The same grouped board under NO_COLOR: headers and state still read.
#[test]
fn fleet_board_wide_no_color() {
    use crate::tui::snapshot_tests::no_color::no_color_snapshot_sized;
    let mut screen = FleetBoardScreen::new(fixture(), now()).with_current_repo("maestro");
    insta::assert_snapshot!(no_color_snapshot_sized(120, 12, |f, theme| {
        screen.draw(f, f.area(), theme)
    }));
}

/// #1275: while a scan runs, the pool rows are already listed and the
/// header says the transcripts are still being read.
#[test]
fn fleet_board_scanning() {
    let mut screen = FleetBoardScreen::scanning(now(), "maestro", 1);
    screen.apply_scan_rows(1, vec![managed("wire the parser", "maestro", 30)]);
    let rendered = render(&mut screen, 110, 12);
    assert!(rendered.contains("Scanning transcripts"), "{rendered}");
    insta::assert_snapshot!(rendered);
}

/// #1092: external and adopted rows come from the real local ~/.claude
/// history, and the board says so while such a row is rendered. The fixture
/// is one external row, so the note can only come from that row.
#[test]
fn board_with_external_row_shows_privacy_note() {
    let mut screen = FleetBoardScreen::new(
        vec![external("add auth endpoint", "api-service", 90_000)],
        now(),
    );
    let rendered = render(&mut screen, 110, 10);
    assert!(
        rendered.contains("EXTERNAL api-service    add auth endpoint"),
        "the external row must be in the frame:\n{rendered}"
    );
    assert!(
        rendered.contains("Reads your real local ~/.claude history."),
        "privacy note missing:\n{rendered}"
    );
    insta::assert_snapshot!(rendered);
}

/// #1092: a managed-only board read nothing outside the pool, so no note —
/// an always-on note is noise.
#[test]
fn board_with_only_managed_rows_shows_no_privacy_note() {
    let mut screen = FleetBoardScreen::new(vec![managed("wire the parser", "maestro", 30)], now());
    let rendered = render(&mut screen, 110, 10);
    assert!(
        !rendered.contains("~/.claude"),
        "managed-only board must not carry the note:\n{rendered}"
    );
    insta::assert_snapshot!(rendered);
}

#[test]
fn board_filter_narrows_rows_by_repo_or_title() {
    let mut screen = FleetBoardScreen::new(fixture(), now());
    type_text(&mut screen, "api");
    insta::assert_snapshot!(render(&mut screen, 110, 10));
}

#[test]
fn board_empty_state_when_nothing_is_found() {
    let mut screen = FleetBoardScreen::new(Vec::new(), now());
    insta::assert_snapshot!(render(&mut screen, 110, 10));
}

#[test]
fn board_no_match_state_names_the_filter() {
    let mut screen = FleetBoardScreen::new(fixture(), now());
    type_text(&mut screen, "zzz");
    insta::assert_snapshot!(render(&mut screen, 110, 10));
}

/// Transcript-derived strings are untrusted: a title or cwd carrying ESC
/// or BEL must reach the buffer as spaces, never as control bytes.
#[test]
fn hostile_title_and_cwd_render_without_control_bytes() {
    let hostile_title = "\u{1b}]0;pwned\u{7}evil\u{1b}[2J";
    let mut row = external(hostile_title, "repo\u{1b}[31m", 60);
    row.cwd = Some(PathBuf::from("/home/dev/\u{7}bell"));
    row.status = "ext\u{1b}".to_string();
    let mut screen = FleetBoardScreen::new(vec![row], now());

    let rendered = render(&mut screen, 110, 8);

    assert!(!rendered.contains('\u{1b}'), "ESC reached the buffer");
    assert!(!rendered.contains('\u{7}'), "BEL reached the buffer");
    assert!(rendered.contains("evil"), "visible text must survive");
}

/// The empty-state headline echoes the filter, so a control byte typed into
/// the filter must not reach the buffer.
#[test]
fn empty_state_echoes_filter_without_control_bytes() {
    let mut screen = FleetBoardScreen::new(fixture(), now());
    screen.handle_input(&key_event(KeyCode::Char('\u{1b}')), InputMode::Insert);

    let rendered = render(&mut screen, 110, 10);

    assert!(
        rendered.contains("No sessions match"),
        "empty state must show"
    );
    assert!(!rendered.contains('\u{1b}'), "ESC reached the buffer");
}

/// A stale row's confirm uses the quiet wording, not the live warning.
#[test]
fn board_stale_confirm() {
    let mut screen = FleetBoardScreen::new(
        vec![external("add auth endpoint", "api-service", 90_000)],
        now(),
    );
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);

    let rendered = render(&mut screen, 110, 24);

    assert!(
        rendered.contains("Adopt this session?"),
        "quiet confirm must show:\n{rendered}"
    );
    assert!(
        !rendered.contains("Session may be live"),
        "stale row must not show the live warning:\n{rendered}"
    );
    insta::assert_snapshot!(rendered);
}

/// The live confirm names the directory, and a hostile title or cwd in it
/// must reach the buffer as spaces, like every other board sink.
#[test]
fn live_confirm_renders_hostile_cwd_without_control_bytes() {
    let mut row = external("evil\u{1b}]0;x\u{7}", "repo", 10);
    row.cwd = Some(PathBuf::from("/home/dev/\u{1b}[2J"));
    let mut screen = FleetBoardScreen::new(vec![row], now());
    screen.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);

    let rendered = render(&mut screen, 110, 24);

    assert!(
        rendered.contains("Session may be live"),
        "confirm must show"
    );
    assert!(rendered.contains("Directory:"), "cwd line must show");
    assert!(!rendered.contains('\u{1b}'), "ESC reached the buffer");
    assert!(!rendered.contains('\u{7}'), "BEL reached the buffer");
}

/// The footer names every board action: adopt or open, sort, filter, back.
/// The hints render in the app footer (`ds::key_hints`, #1258).
#[test]
fn fleet_board_footer_keymap() {
    use crate::tui::ds::key_hints;
    use crate::tui::screens::Screen;
    let screen = FleetBoardScreen::new(fixture(), now());

    let hints = key_hints::from_pairs(&screen.footer_hints());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 1)).unwrap();
    let theme = crate::tui::theme::Theme::dark();
    terminal
        .draw(|f| key_hints::draw(f, f.area(), &hints, true, &theme))
        .unwrap();
    let rendered = format!("{}", terminal.backend());
    let footer = rendered.lines().next().expect("one footer row");

    for token in ["Navigate", "Filter", "Sort", "Open/Adopt", "Back"] {
        assert!(footer.contains(token), "footer lacks {token}: {footer}");
    }
    insta::assert_snapshot!(footer.trim_end());
}
