//! End chat dialog copy and layout on `InteractionScreen` (#1242, #1293).
//!
//! The dialog must say what confirming does (the #1242 modal used to
//! promise the worktree was kept while the teardown wiped it) and stay
//! readable at the 80x24 floor with real-length worktree paths. Since #1293
//! it is the shared `TypedConfirm`. Tests draw the screen and read the
//! buffer; `FakeClock` keeps them off real time, and no git or disk is
//! touched.

use super::InteractionScreen;
use super::lifecycle::FakeClock;
use std::path::PathBuf;

/// Draw `screen` with the End chat dialog open on a `w`x`h` terminal and
/// return the rendered buffer as one string.
fn draw_quit_modal_text(screen: &mut InteractionScreen, w: u16, h: u16) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    screen.end_confirm = Some(screen.end_chat_confirm());
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    let theme = crate::tui::theme::Theme::dark();
    terminal
        .draw(|f| screen.draw_impl(f, f.area(), &theme))
        .unwrap();
    format!("{:?}", terminal.backend())
}

// #1242: the dialog must say what confirming does. It used to promise the
// worktree was "kept for manual inspection" while `begin_quit_teardown`
// wiped it.
#[test]
fn quit_modal_text_matches_teardown() {
    let trusted = InteractionScreen::with_ports(
        42,
        PathBuf::from("/tmp/maestro/issue-42"),
        "feat/issue-42".to_string(),
        PathBuf::from("/tmp/maestro"),
        Box::new(FakeClock::new()),
    );
    let untrusted = InteractionScreen::with_ports(
        42,
        PathBuf::from("."),
        "maestro/issue-42".to_string(),
        PathBuf::new(), // empty root → teardown is skipped
        Box::new(FakeClock::new()),
    );

    for mut screen in [trusted, untrusted] {
        let drawn = draw_quit_modal_text(&mut screen, 120, 40);
        screen.begin_quit_teardown();
        let wipes = screen.take_pending_teardown_dispatch().is_some();

        assert!(
            !drawn.contains("kept for manual inspection"),
            "the dialog must not promise the worktree is kept:\n{drawn}"
        );
        assert_eq!(
            drawn.contains("lost   worktree"),
            wipes,
            "dialog names the removal iff teardown will run (wipes={wipes}):\n{drawn}"
        );
        if wipes {
            assert!(drawn.contains("/tmp/maestro/issue-42"), "{drawn}");
            assert!(drawn.contains("local branch feat/issue-42"), "{drawn}");
            assert!(
                drawn.contains("the remote branch, if pushed (no PR was created)"),
                "{drawn}"
            );
            // #1746: quit commits them locally as WIP; nothing is pushed.
            let saved = "kept   uncommitted files, as a local WIP commit, not pushed";
            assert!(drawn.contains(saved), "{drawn}");
        } else {
            assert!(drawn.contains("nothing is deleted"), "{drawn}");
        }
    }
}

// #1242 judge: at the 80x24 floor, with a real-length worktree path, every
// fact must still be on screen — nothing cut at the dialog edge.
#[test]
fn quit_modal_fits_80x24_with_long_path() {
    let path = "/Users/x/projects/maestro/.maestro/worktrees/issue-1242";
    let mut screen = InteractionScreen::with_ports(
        1242,
        PathBuf::from(path),
        "maestro/issue-1242".to_string(),
        PathBuf::from("/Users/x/projects/maestro/.maestro/worktrees"),
        Box::new(FakeClock::new()),
    );

    let drawn = draw_quit_modal_text(&mut screen, 80, 24);

    assert!(drawn.contains(path), "full worktree path:\n{drawn}");
    assert!(
        drawn.contains("local branch maestro/issue-1242"),
        "branch:\n{drawn}"
    );
    assert!(
        drawn.contains("the remote branch, if pushed (no PR was created)"),
        "{drawn}"
    );
    assert!(drawn.contains("Type 1242 to confirm"), "{drawn}");
    assert!(drawn.contains("Esc"), "the way out:\n{drawn}");
}

// A path wider than the dialog row keeps its end (`…/issue-N`) instead of
// being cut at the right edge, and the rows below it still show.
#[test]
fn quit_modal_keeps_path_tail_wider_than_80_cols() {
    let root =
        "/Users/someone-with-a-long-name/projects/a-very-long-project-directory/.maestro/worktrees";
    let mut screen = InteractionScreen::with_ports(
        1242,
        PathBuf::from(format!("{root}/issue-1242")),
        "maestro/issue-1242".to_string(),
        PathBuf::from(root),
        Box::new(FakeClock::new()),
    );

    let drawn = draw_quit_modal_text(&mut screen, 80, 24);
    assert!(
        drawn.contains("…") && drawn.contains("worktrees/issue-1242"),
        "path tail cut:\n{drawn}"
    );
    assert!(drawn.contains("Type 1242 to confirm"), "{drawn}");
}
