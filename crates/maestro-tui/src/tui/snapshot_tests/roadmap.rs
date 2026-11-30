use crate::provider::types::Milestone;
use crate::tui::screens::roadmap::{RoadmapEntry, RoadmapScreen, SemVer};
use crate::tui::theme::Theme;
use chrono::NaiveDate;
use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

fn roadmap_entry(index: u64) -> RoadmapEntry {
    RoadmapEntry {
        milestone: Milestone {
            number: index,
            title: format!("v0.0.{index}"),
            description: String::new(),
            state: "open".to_string(),
            open_issues: 1,
            closed_issues: 0,
            due_on: None,
            created_at: None,
        },
        semver: SemVer {
            major: 0,
            minor: 0,
            patch: index as u32,
        },
        issues: Vec::new(),
        fetch_error: None,
    }
}

fn milestone(
    number: u64,
    title: &str,
    state: &str,
    open: u32,
    closed: u32,
    due_on: Option<&str>,
) -> RoadmapEntry {
    RoadmapEntry {
        semver: SemVer::parse_or_zero(title),
        milestone: Milestone {
            number,
            title: title.into(),
            description: String::new(),
            state: state.into(),
            open_issues: open,
            closed_issues: closed,
            due_on: due_on.map(str::to_string),
            created_at: None,
        },
        issues: Vec::new(),
        fetch_error: None,
    }
}

/// One milestone per group and per health state. Milestone 34 has a failed
/// issue fetch and is expanded so the error line shows.
fn roadmap_fixture() -> RoadmapScreen {
    let mut screen = RoadmapScreen::new();
    let mut failed = milestone(34, "v0.34.0", "open", 2, 0, None);
    failed.fetch_error = Some("gh: rate limited".into());
    screen.set_entries(vec![
        milestone(31, "v0.31.0", "open", 3, 3, Some("2026-11-25T08:00:00Z")),
        milestone(32, "v0.32.0", "open", 2, 1, Some("2026-12-03T08:00:00Z")),
        failed,
        milestone(35, "v0.35.0", "open", 5, 0, Some("2027-02-01T08:00:00Z")),
        milestone(33, "v0.33.0", "open", 0, 4, None),
        milestone(30, "v0.30.0", "closed", 0, 12, None),
    ]);
    screen.expanded.insert(34);
    screen
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 30).expect("valid date")
}

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    let mut output = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            output.push_str(buffer[(x, y)].symbol());
        }
        output.push('\n');
    }
    output
}

#[test]
fn roadmap_scrolls_to_cursor_at_bottom_of_visible_window() {
    let mut terminal = Terminal::new(TestBackend::new(80, 18)).unwrap();
    let theme = Theme::dark();
    let mut screen = RoadmapScreen::new();
    screen.entries = (0..30).map(roadmap_entry).collect();
    screen.cursor = 25;

    terminal
        .draw(|f| {
            crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 0, today());
        })
        .unwrap();

    let output = buffer_text(&terminal);
    assert!(
        output.contains("  v0.0.25"),
        "focused roadmap row should be visible:\n{output}"
    );
    assert_snapshot!(terminal.backend());
}

#[test]
fn roadmap_loading_empty_state_uses_spinner() -> anyhow::Result<()> {
    let mut terminal = Terminal::new(TestBackend::new(80, 18))?;
    let theme = Theme::dark();
    let mut screen = RoadmapScreen::new();
    screen.is_loading = true;

    terminal.draw(|f| {
        crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 3, today());
    })?;

    let output = buffer_text(&terminal);
    assert!(
        output.contains("⠸ Fetching milestones from GitHub…"),
        "roadmap loading state should render the tick 3 braille frame:\n{output}"
    );
    assert_snapshot!(terminal.backend());
    Ok(())
}

#[test]
fn roadmap_wide() -> anyhow::Result<()> {
    let mut terminal = Terminal::new(TestBackend::new(150, 22))?;
    let theme = Theme::dark();
    let mut screen = roadmap_fixture();

    terminal.draw(|f| {
        crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 0, today());
    })?;

    let output = buffer_text(&terminal);
    assert!(output.contains("── Ready to close ──"), "{output}");
    assert!(output.contains("── Shipped ──"), "{output}");
    assert!(output.contains("Health: ✗ late"), "{output}");
    assert_snapshot!(terminal.backend());
    Ok(())
}

#[test]
fn roadmap_compact() -> anyhow::Result<()> {
    let mut terminal = Terminal::new(TestBackend::new(80, 22))?;
    let theme = Theme::dark();
    let mut screen = roadmap_fixture();

    terminal.draw(|f| {
        crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 0, today());
    })?;

    let output = buffer_text(&terminal);
    assert!(output.contains("── Next up ──"), "{output}");
    assert!(output.contains("Health: ✗ late"), "{output}");
    assert_snapshot!(terminal.backend());
    Ok(())
}

#[test]
fn roadmap_focused_row_keeps_health_colour() -> anyhow::Result<()> {
    let mut terminal = Terminal::new(TestBackend::new(80, 22))?;
    let theme = Theme::dark();
    let mut screen = roadmap_fixture();
    // v0.31.0 is late; it is the fourth row after sorting.
    screen.cursor = 3;

    terminal.draw(|f| {
        crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 0, today());
    })?;

    let buffer = terminal.backend().buffer();
    let row = (0..buffer.area.height)
        .find(|&y| buffer_row(buffer, y).contains("v0.31.0"))
        .expect("focused milestone row is drawn");
    let x = (0..buffer.area.width)
        .find(|&x| buffer[(x, row)].symbol() == "✗")
        .expect("late glyph is drawn on the focused row");
    assert_eq!(
        buffer[(x, row)].fg,
        theme.accent_error,
        "focused row should keep its health colour"
    );
    Ok(())
}

fn buffer_row(buffer: &ratatui::buffer::Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol().to_string())
        .collect()
}

#[test]
fn roadmap_title_describes_row_order() -> anyhow::Result<()> {
    let mut terminal = Terminal::new(TestBackend::new(80, 22))?;
    let theme = Theme::dark();
    let mut screen = roadmap_fixture();

    terminal.draw(|f| {
        crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &theme, 0, today());
    })?;

    let output = buffer_text(&terminal);
    assert!(
        output.contains(" Milestones (by group, newest first) "),
        "{output}"
    );
    assert!(!output.contains("descending semver"), "{output}");
    Ok(())
}
