//! Milestone review: Findings and Changes steps (#1283).

use super::*;
use crossterm::event::KeyCode;

use crate::provider::types::{Issue, Milestone};
use crate::tui::screens::milestone_health::{HealthInput, MilestoneHealthScreen, draw};
use crate::tui::theme::Theme;
use insta::assert_snapshot;

const READY: &str = "## Overview\n\nx\n\n## Expected Behavior\n\nx\n\n## Acceptance Criteria\n\n- [ ] one\n\n## Files to Modify\n\nx\n\n## Test Hints\n\nx\n\n## Definition of Done\n\nx\n\n## Blocked By\n\n";

fn issue(number: u64, title: &str, blocked_by: &str) -> Issue {
    Issue {
        number,
        title: title.to_string(),
        body: format!("{READY}{blocked_by}\n"),
        labels: vec!["type:feature".to_string()],
        state: "open".to_string(),
        html_url: format!("https://github.com/owner/repo/issues/{number}"),
        milestone: Some(61),
        assignees: vec![],
    }
}

/// Findings of every severity: a wrong level, a missing issue, a DoR gap
/// and a blocker outside the milestone.
fn screen_at_findings() -> MilestoneHealthScreen {
    let milestone = Milestone {
        number: 61,
        title: "v0.32.0 — UX Spine".to_string(),
        description: "UX Spine.\n\n## Dependency Graph\n\nLevel 0:\n• #1 theme\n• #2 crumbs\n• #4 stats\n\nSequence: #1 ∥ #2 ∥ #4\n".to_string(),
        state: "open".to_string(),
        open_issues: 4,
        closed_issues: 2,
        due_on: None,
        created_at: None,
    };
    let mut weak = issue(3, "stepper", "- None");
    weak.body = "## Overview\n\nonly this\n\n## Blocked By\n\n- None\n".to_string();
    let issues = vec![
        issue(1, "theme", "- None"),
        issue(2, "crumbs", "- #1 theme"),
        weak,
        issue(4, "stats", "- #99 elsewhere"),
    ];
    let mut screen = MilestoneHealthScreen::new();
    screen
        .state
        .transition(HealthInput::DataFetched(Ok((milestone, issues))));
    screen
}

fn render(screen: &MilestoneHealthScreen) -> String {
    let mut terminal = test_terminal();
    let theme = Theme::dark();
    terminal
        .draw(|f| draw::draw(f, f.area(), &theme, screen, 0))
        .unwrap();
    format!("{}", terminal.backend())
}

#[test]
fn milestone_review_findings() {
    assert_snapshot!(render(&screen_at_findings()));
}

#[test]
fn milestone_review_changes() {
    // Not armed: the armed countdown reads the wall clock.
    let mut screen = screen_at_findings();
    for key in [KeyCode::Enter, KeyCode::Down, KeyCode::Char(' ')] {
        screen.state.transition(HealthInput::Key(key));
    }
    assert_snapshot!(render(&screen));
}
