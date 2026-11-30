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
