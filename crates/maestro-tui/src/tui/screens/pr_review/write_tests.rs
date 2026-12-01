//! Armed writes, the merge gate in the dialog, and the list/detail snapshots.

use super::session::SessionLink;
use super::*;
use crate::provider::types::{PrCheck, PullRequest, ReviewEvent};
use crate::tui::navigation::InputMode;
use crate::tui::screens::Screen;
use crate::tui::screens::test_helpers::key_event;
use crate::tui::theme::Theme;
use crossterm::event::KeyCode;
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;

const HEAD_SHA: &str = "abcdef1234567";

fn check(name: &str, conclusion: &str, details_url: &str) -> PrCheck {
    PrCheck {
        name: name.into(),
        status: if conclusion.is_empty() {
            "IN_PROGRESS".into()
        } else {
            "COMPLETED".into()
        },
        conclusion: conclusion.into(),
        details_url: details_url.into(),
    }
}

fn pr(number: u64, branch: &str, checks: Vec<PrCheck>) -> PullRequest {
    PullRequest {
        number,
        title: "Fix something".into(),
        body: String::new(),
        state: "open".into(),
        html_url: String::new(),
        head_branch: branch.into(),
        base_branch: "main".into(),
        author: "carlos".into(),
        labels: vec![],
        draft: false,
        mergeable: true,
        additions: 10,
        deletions: 5,
        changed_files: 3,
        merge_state_status: "CLEAN".into(),
        review_decision: String::new(),
        checks,
        head_ref_oid: HEAD_SHA.into(),
        created_at: String::new(),
    }
}

fn press(screen: &mut PrReviewScreen, code: KeyCode) -> ScreenAction {
    screen.handle_input(&key_event(code), InputMode::Normal)
}

fn detail(pr: PullRequest) -> PrReviewScreen {
    let mut screen = PrReviewScreen::new();
    screen.set_prs(vec![pr.clone()]);
    screen.set_pr_detail(pr);
    screen
}

fn render(screen: &mut PrReviewScreen, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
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

#[test]
fn pr_writes_armed() {
    // Comment: the first Enter arms, the second posts.
    let mut comment = detail(pr(1, "maestro/issue-1", vec![]));
    comment.open_submit_form();
    comment.handle_input(&key_event(KeyCode::Char('h')), InputMode::Insert);
    comment.handle_input(&key_event(KeyCode::Char('i')), InputMode::Insert);
    assert_eq!(
        comment.handle_input(&key_event(KeyCode::Enter), InputMode::Insert),
        ScreenAction::None,
        "first Enter must not post the comment"
    );
    assert_eq!(
        comment.handle_input(&key_event(KeyCode::Enter), InputMode::Insert),
        ScreenAction::SubmitPrReview {
            pr_number: 1,
            event: ReviewEvent::Comment,
            body: "hi".into(),
        }
    );

    // Re-run: R opens the dialog, Enter arms, Enter re-runs the failed jobs.
    let failing = pr(
        2,
        "maestro/issue-2",
        vec![check(
            "build",
            "FAILURE",
            "https://github.com/o/r/actions/runs/77/job/9",
        )],
    );
    let mut rerun = detail(failing);
    assert_eq!(press(&mut rerun, KeyCode::Char('R')), ScreenAction::None);
    assert!(rerun.modal.is_some(), "R opens the re-run dialog");
    assert_eq!(press(&mut rerun, KeyCode::Enter), ScreenAction::None);
    assert_eq!(
        press(&mut rerun, KeyCode::Enter),
        ScreenAction::RerunFailedChecks { run_id: 77 }
    );

    // Merge: M opens the dialog, Enter arms, Enter merges at the head we showed.
    let mut merge = detail(pr(
        3,
        "maestro/issue-3",
        vec![check("build", "SUCCESS", "")],
    ));
    assert_eq!(press(&mut merge, KeyCode::Char('M')), ScreenAction::None);
    assert_eq!(press(&mut merge, KeyCode::Enter), ScreenAction::None);
    assert_eq!(
        press(&mut merge, KeyCode::Enter),
        ScreenAction::MergePr {
            pr_number: 3,
            head_sha: HEAD_SHA.into(),
        }
    );
    assert!(merge.modal.is_none(), "a committed write closes the dialog");
}

#[test]
fn merge_gate_blocks_red_checks() {
    let red = pr(
        4,
        "maestro/issue-4",
        vec![
            check("build", "FAILURE", ""),
            check("lint", "", ""),
            check("docs", "SUCCESS", ""),
        ],
    );
    let mut screen = detail(red);
    press(&mut screen, KeyCode::Char('M'));
    let Some(PrModal::Merge(dialog)) = screen.modal.as_ref() else {
        panic!("M must open the merge dialog");
    };
    assert!(
        dialog.is_blocked(),
        "a failed or running check blocks the merge"
    );

    // Enter does nothing, however many times it is pressed.
    assert_eq!(press(&mut screen, KeyCode::Enter), ScreenAction::None);
    assert_eq!(press(&mut screen, KeyCode::Enter), ScreenAction::None);
    assert!(
        matches!(screen.modal, Some(PrModal::Merge(_))),
        "the blocked dialog stays open"
    );
}

#[test]
fn prs_list_wide() {
    let mut screen = PrReviewScreen::new();
    screen.set_sessions(vec![SessionLink {
        issue_number: 42,
        model: "opus".into(),
        cost_usd: 1.25,
        worktree: Some(PathBuf::from("/wt/issue-42")),
    }]);
    screen.set_prs(vec![
        pr(7, "maestro/issue-7", vec![check("build", "FAILURE", "")]),
        pr(42, "maestro/issue-42", vec![check("build", "SUCCESS", "")]),
        pr(9, "feature/login", vec![check("build", "", "")]),
    ]);
    insta::assert_snapshot!("prs_list_wide", render(&mut screen, 120, 16));
}

#[test]
fn pr_detail_regular() {
    let mut screen = PrReviewScreen::new();
    screen.set_sessions(vec![SessionLink {
        issue_number: 7,
        model: "opus".into(),
        cost_usd: 1.25,
        worktree: Some(PathBuf::from("/wt/issue-7")),
    }]);
    screen.set_prs(vec![pr(
        7,
        "maestro/issue-7",
        vec![check("build", "FAILURE", ""), check("lint", "SUCCESS", "")],
    )]);
    screen.set_pr_detail(pr(
        7,
        "maestro/issue-7",
        vec![check("build", "FAILURE", ""), check("lint", "SUCCESS", "")],
    ));
    insta::assert_snapshot!("pr_detail_regular", render(&mut screen, 90, 24));
}
