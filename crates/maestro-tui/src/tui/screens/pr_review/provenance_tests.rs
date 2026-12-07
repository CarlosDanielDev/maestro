//! #1692: PRs without a live session keep their state visible, the user's
//! own `[Maestro]` PRs group apart from other authors', and Merge stays
//! gated by the #1608 provenance rule (same-repo plus a session's PR number).

use super::session::SessionLink;
use super::write_tests::{check, pr, press, render};
use super::*;
use crate::provider::types::PullRequest;
use crossterm::event::KeyCode;

fn session(number: u64) -> SessionLink {
    SessionLink {
        issue_number: number,
        pr_number: Some(number),
        model: "opus".into(),
        cost_usd: 1.25,
        worktree: None,
    }
}

fn titled(number: u64, title: &str, checks: Vec<crate::provider::types::PrCheck>) -> PullRequest {
    let mut p = pr(number, &format!("maestro/issue-{number}"), checks);
    p.title = title.into();
    p.author = "CarlosDanielDev".into();
    p
}

/// The issue's repo: no running session, `[Maestro]` PRs from earlier runs
/// (one conflicting), and PRs opened by hand (one with a failed check).
fn issue_repo() -> Vec<PullRequest> {
    let mut conflicting = titled(
        6,
        "[Maestro] #3 Add tests for the list output format",
        vec![],
    );
    conflicting.merge_state_status = "DIRTY".into();
    conflicting.mergeable = false;
    let mut by_hand_red = titled(
        24,
        "Add remove <n> command to delete a to-do by number",
        vec![check("build", "FAILURE", "")],
    );
    by_hand_red.head_branch = "feature/remove".into();
    let mut by_hand = titled(
        23,
        "Add count command printing total and done to-dos",
        vec![check("build", "SUCCESS", "")],
    );
    by_hand.head_branch = "feature/count".into();
    let mut changes = titled(
        22,
        "Add --version flag printing the package version",
        vec![check("build", "SUCCESS", "")],
    );
    changes.head_branch = "feature/version".into();
    changes.review_decision = "CHANGES_REQUESTED".into();
    vec![
        by_hand_red,
        by_hand,
        changes,
        titled(
            17,
            "[Maestro] #13 Add `--version` flag printing the package version",
            vec![check("build", "SUCCESS", "")],
        ),
        conflicting,
    ]
}

fn row_of(screen: &str, number: u64) -> &str {
    let tag = format!("#{number} ");
    screen
        .lines()
        .find(|l| l.contains(&tag))
        .unwrap_or_else(|| panic!("no row for #{number} in:\n{screen}"))
}

fn line_index(screen: &str, needle: &str) -> usize {
    screen
        .lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?} in:\n{screen}"))
}

#[test]
fn pr_review_foreign_pr_shows_state() {
    let mut screen = PrReviewScreen::new();
    screen.set_prs(issue_repo());
    // At 80 columns a long title is cut, never the state after it.
    for width in [140, 80] {
        let out = render(&mut screen, width, 16);
        assert!(row_of(&out, 6).contains("conflict"), "{out}");
        assert!(row_of(&out, 24).contains("CI failed"), "{out}");
        assert!(row_of(&out, 22).contains("changes requested"), "{out}");
        assert!(!row_of(&out, 23).contains("conflict"), "{out}");
    }
}

#[test]
fn pr_review_own_prs_not_from_others() {
    let mut screen = PrReviewScreen::new();
    screen.set_prs(issue_repo());
    let out = render(&mut screen, 140, 16);
    let own = line_index(&out, "From maestro (stale)");
    let others = line_index(&out, "From others");
    for number in [6, 17] {
        let row = line_index(&out, &format!("#{number} "));
        assert!(
            own < row && row < others,
            "#{number} under its own header:\n{out}"
        );
    }
    for number in [22, 23, 24] {
        assert!(
            line_index(&out, &format!("#{number} ")) > others,
            "#{number}:\n{out}"
        );
    }
    // A fork with the same title prefix is still another author's PR.
    let mut fork = titled(
        30,
        "[Maestro] #9 Not ours",
        vec![check("build", "SUCCESS", "")],
    );
    fork.is_cross_repository = true;
    screen.set_prs(vec![fork]);
    let out = render(&mut screen, 140, 8);
    assert!(!out.contains("From maestro (stale)"), "{out}");
    assert!(out.contains("From others"), "{out}");
}

fn merge_commits(screen: &mut PrReviewScreen) -> bool {
    press(screen, KeyCode::Char('M'));
    press(screen, KeyCode::Enter);
    matches!(press(screen, KeyCode::Enter), ScreenAction::MergePr { .. })
}

#[test]
fn pr_review_merge_still_gated() {
    // Clean, green PRs with no session (an earlier [Maestro] run, a PR by
    // hand) and a green fork that claims a session's number: M refuses all.
    let green = || vec![check("build", "SUCCESS", "")];
    let mut fork = titled(42, "[Maestro] #42 Fork", green());
    fork.is_cross_repository = true;
    let cases = [
        (
            "stale maestro",
            titled(17, "[Maestro] #13 Add version", green()),
            vec![],
        ),
        ("by hand", titled(23, "Add count command", green()), vec![]),
        ("fork", fork, vec![session(42)]),
    ];
    for (why, refused, sessions) in cases {
        let mut list = PrReviewScreen::new();
        list.set_sessions(sessions.clone());
        list.set_prs(vec![refused.clone()]);
        assert!(
            !merge_commits(&mut list),
            "{why}: M from the list must not merge"
        );

        let mut detail = PrReviewScreen::new();
        detail.set_sessions(sessions);
        detail.set_prs(vec![refused.clone()]);
        detail.set_pr_detail(refused);
        let out = render(&mut detail, 100, 24);
        assert!(
            out.contains("Blocked: not from a maestro session"),
            "{why}:\n{out}"
        );
        assert!(
            !merge_commits(&mut detail),
            "{why}: M from the detail must not merge"
        );
    }

    // The same green PR with its session still merges.
    let mut ours = PrReviewScreen::new();
    ours.set_sessions(vec![session(17)]);
    ours.set_prs(vec![titled(17, "[Maestro] #13 Add version", green())]);
    assert!(merge_commits(&mut ours), "a session's own PR still merges");
}

#[test]
fn screen_snapshot_80x24() {
    let mut screen = PrReviewScreen::new();
    screen.set_prs(issue_repo());
    insta::assert_snapshot!("screen_snapshot_80x24", render(&mut screen, 80, 24));
}

/// #1688: at 80 columns the title is cut first, so `no session` and `no CI`
/// stay on the row; a row too wide even then ends with `…`, never a silent cut.
#[test]
fn pr_row_truncates_title_first() {
    let mut screen = PrReviewScreen::new();
    let mut long_author = titled(30, "Add a very long title that cannot fit", vec![]);
    long_author.author = "a-contributor-with-a-really-long-github-login-name".into();
    screen.set_prs(vec![
        titled(6, "[Maestro] #3 Add a long title here", vec![]),
        long_author,
    ]);
    let out = render(&mut screen, 80, 24);
    let row = row_of(&out, 6);
    assert!(row.contains("no session") && row.contains("no CI"), "{out}");
    assert!(
        row.trim_end_matches('│').trim_end().ends_with("+10 -5"),
        "{out}"
    );
    let wide = row_of(&out, 30).trim_end_matches('│').trim_end();
    assert!(
        wide.ends_with("+10 -5") || wide.ends_with('…'),
        "cut without …: {wide:?}\n{out}"
    );
}
