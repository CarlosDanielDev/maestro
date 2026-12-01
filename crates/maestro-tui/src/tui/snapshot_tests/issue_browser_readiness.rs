//! Issues browser rows (#1268): milestone groups, state glyphs, readiness.

use super::*;
use crate::tui::screens::Screen;
use crate::tui::screens::issue_browser::IssueBrowserScreen;
use crate::tui::theme::Theme;
use insta::assert_snapshot;

/// Three issues over two milestone groups, one blocked by another and one
/// with a live session (#1268 row states and readiness).
fn grouped_issues() -> Vec<crate::provider::types::Issue> {
    let issue = |number, title: &str, milestone, labels: &[&str], body: &str| {
        crate::provider::types::Issue {
            number,
            title: title.to_string(),
            body: body.to_string(),
            labels: labels.iter().map(|l| l.to_string()).collect(),
            state: "open".to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{number}"),
            milestone,
            assignees: vec![],
        }
    };
    vec![
        issue(
            101,
            "Add login flow",
            Some(3),
            &["maestro:ready", "blocked-by:#102"],
            "## Overview\n\nSign in with a token.\n",
        ),
        issue(
            102,
            "Fix database crash",
            Some(3),
            &["maestro:in-progress"],
            "## Overview\n\nThe pool drops rows.\n",
        ),
        issue(103, "Add logout endpoint", None, &["maestro:ready"], ""),
    ]
}

fn grouped_screen() -> IssueBrowserScreen {
    let mut screen = IssueBrowserScreen::new(grouped_issues());
    screen.set_running_issues(std::collections::HashSet::from([102]));
    screen
}

#[test]
fn issues_wide() {
    let mut terminal = Terminal::new(TestBackend::new(150, 24)).unwrap();
    let theme = Theme::dark();
    let mut screen = grouped_screen();

    terminal
        .draw(|f| {
            screen.draw(f, f.area(), &theme);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn issues_compact() {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let theme = Theme::dark();
    let mut screen = grouped_screen();

    terminal
        .draw(|f| {
            screen.draw(f, f.area(), &theme);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}
