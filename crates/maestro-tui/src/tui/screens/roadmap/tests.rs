//! Roadmap tests for groups and kept fetch errors (#1272).

use crate::provider::github::client::mock::MockGitHubClient;
use crate::provider::types::Milestone;
use crate::tui::screens::roadmap::loader::load_roadmap;
use crate::tui::screens::roadmap::state::RoadmapScreen;
use crate::tui::screens::roadmap::types::{Group, RoadmapEntry, SemVer};

fn ms(number: u64, title: &str, state: &str, open: u32, closed: u32) -> Milestone {
    Milestone {
        number,
        title: title.into(),
        description: String::new(),
        state: state.into(),
        open_issues: open,
        closed_issues: closed,
        due_on: None,
        created_at: None,
    }
}

fn entry_of(milestone: Milestone) -> RoadmapEntry {
    RoadmapEntry {
        semver: SemVer::parse_or_zero(&milestone.title),
        milestone,
        issues: Vec::new(),
        fetch_error: None,
    }
}

#[test]
fn roadmap_ready_to_close_group() {
    let next_up = ms(2, "v0.31.0", "open", 3, 2);
    let ready = ms(3, "v0.30.5", "open", 0, 4);
    let shipped = ms(4, "v0.29.0", "closed", 0, 9);
    let empty_open = ms(5, "v0.32.0", "open", 0, 0);

    assert_eq!(Group::of(&next_up), Group::NextUp);
    assert_eq!(Group::of(&ready), Group::ReadyToClose);
    assert_eq!(Group::of(&shipped), Group::Shipped);
    // An open milestone with no issues at all has no work done yet.
    assert_eq!(Group::of(&empty_open), Group::NextUp);

    let mut screen = RoadmapScreen::new();
    screen.set_entries(vec![entry_of(shipped), entry_of(ready), entry_of(next_up)]);

    let order: Vec<u64> = screen.entries.iter().map(|e| e.milestone.number).collect();
    assert_eq!(order, vec![2, 3, 4]);
    assert!(screen.starts_group(0));
    assert!(screen.starts_group(1));
    assert!(screen.starts_group(2));
    // One heading row per group plus one row per milestone.
    assert_eq!(screen.rendered_row_count(), 6);
}

#[tokio::test]
async fn roadmap_keeps_milestone_errors() {
    let mock = MockGitHubClient::new();
    mock.set_milestones(vec![ms(1, "v0.31.0", "open", 2, 1)]);
    mock.set_list_issues_by_milestone_error("gh: rate limited");

    let entries = load_roadmap(&mock).await.expect("milestone list loads");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].fetch_error.as_deref(), Some("gh: rate limited"));
    assert_eq!(entries[0].milestone.open_issues, 2);
}

#[test]
fn focused_at_risk_health_cell_has_no_selection_background() {
    use crate::tui::theme::Theme;
    use chrono::NaiveDate;
    use ratatui::{Terminal, backend::TestBackend};

    // Due in 2 days with 1 of 3 issues closed: at risk.
    let today = NaiveDate::from_ymd_opt(2026, 11, 30).expect("valid date");
    let mut at_risk = ms(7, "v0.40.0", "open", 2, 1);
    at_risk.due_on = Some("2026-12-02T00:00:00Z".into());
    let mut screen = RoadmapScreen::new();
    screen.set_entries(vec![entry_of(at_risk)]);
    screen.cursor = 0;

    // `retro` uses the same colour for the at-risk text and the selection background.
    let theme = Theme::retro();
    assert_eq!(theme.accent_warning, theme.selection_bg);

    let mut terminal = Terminal::new(TestBackend::new(100, 12)).expect("terminal");
    terminal
        .draw(|f| {
            super::draw::draw(f, f.area(), &mut screen, &theme, 0, today);
        })
        .expect("draw");
    let buf = terminal.backend().buffer();

    // Find the focused milestone's row by its title, so the legend can never match.
    let width = buf.area.width as usize;
    let row_cells = |row: usize| &buf.content()[row * width..(row + 1) * width];
    let row_text = |row: usize| -> String { row_cells(row).iter().map(|c| c.symbol()).collect() };
    let row = (0..buf.area.height as usize)
        .find(|&r| row_text(r).contains("v0.40.0"))
        .expect("focused milestone row is drawn");
    let cells = row_cells(row);
    let title = cells
        .iter()
        .find(|c| c.symbol() == "v")
        .expect("title is drawn");
    let health = cells
        .iter()
        .find(|c| c.symbol() == "◐")
        .expect("health glyph is on the focused row");

    assert_eq!(health.fg, theme.accent_warning, "health keeps its colour");
    assert_ne!(
        health.bg, theme.selection_bg,
        "selection highlight stops at the title"
    );
    assert_eq!(title.bg, theme.selection_bg, "title keeps the selection");
}
