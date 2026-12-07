use super::*;
use crate::provider::types::Issue;
use crate::tui::screens::{IssueBrowserScreen, Screen, ScreenAction};
use crate::tui::theme::Theme;
use ratatui::{Terminal, backend::TestBackend};

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn ctrl_s() -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
}

fn budget(spent: f64) -> LaunchBudget {
    LaunchBudget {
        model: "opus".into(),
        per_session_usd: 5.0,
        total_usd: 50.0,
        alert_threshold_pct: 80,
        spent,
    }
}

fn issue(number: u64, title: &str) -> Issue {
    Issue {
        number,
        title: title.to_string(),
        body: String::new(),
        labels: vec![],
        state: "open".to_string(),
        html_url: format!("https://github.com/owner/repo/issues/{number}"),
        milestone: None,
        assignees: vec![],
    }
}

fn single(spent: f64) -> LaunchDialog {
    let mut d = LaunchDialog::new(vec![(42, "Fix crash".into())], LaunchMode::Autonomous);
    d.set_budget(budget(spent));
    d
}

fn render_screen(screen: &mut IssueBrowserScreen) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 32)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    format!("{}", terminal.backend())
}

#[test]
fn launch_mode_flags() {
    assert_eq!(LaunchMode::Autonomous.flags(), (true, false));
    assert_eq!(LaunchMode::ChatUntilPr.flags(), (true, true));
    assert_eq!(LaunchMode::ChatOpen.flags(), (false, true));
    // Three modes, three distinct flag pairs: no option without effect.
    let all: std::collections::HashSet<_> = LaunchMode::ALL.iter().map(|m| m.flags()).collect();
    assert_eq!(all.len(), 3);
}

#[test]
fn launch_mode_from_defaults_keeps_behavior_launch_working() {
    assert_eq!(
        LaunchMode::from_defaults((true, false)),
        LaunchMode::Autonomous
    );
    assert_eq!(
        LaunchMode::from_defaults((false, false)),
        LaunchMode::Autonomous
    );
    assert_eq!(
        LaunchMode::from_defaults((true, true)),
        LaunchMode::ChatUntilPr
    );
    assert_eq!(
        LaunchMode::from_defaults((false, true)),
        LaunchMode::ChatOpen
    );
    for mode in LaunchMode::ALL {
        assert_eq!(LaunchMode::from_defaults(mode.flags()), mode);
    }
}

#[test]
fn launch_dialog_block_disables() {
    // 49.80 spent + 0.50 projected (10% of the $5 per-session cap) >= $50.
    let mut d = single(49.8);
    assert_eq!(
        d.block_reason().as_deref(),
        Some("over the cap ($50.30 of $50.00)")
    );
    // Enter in Instructions is a newline (never a launch, even when locked).
    assert_eq!(d.handle_input(&key(KeyCode::Enter)), LaunchAction::None);
    assert_eq!(d.editor_text(), "\n");
    d.focus = LaunchFocus::Mode;
    assert_eq!(d.handle_input(&key(KeyCode::Enter)), LaunchAction::None);
    // ⌃S is the launch chord and stays locked too.
    assert_eq!(d.handle_input(&ctrl_s()), LaunchAction::None);
    // Esc still leaves.
    assert_eq!(d.handle_input(&key(KeyCode::Esc)), LaunchAction::Cancel);

    // The screen shows the lock and its reason, and Enter launches nothing.
    let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
    screen.set_launch_budget(budget(49.8));
    screen.open_launch_overlay_for_selected();
    let text = render_screen(&mut screen);
    assert!(
        text.contains("⊘ locked: over the cap ($50.30 of $50.00)"),
        "{text}"
    );
    let action = screen.handle_input(
        &key(KeyCode::Enter),
        crate::tui::navigation::InputMode::Insert,
    );
    assert_eq!(action, ScreenAction::None);
    assert!(
        screen.launch_dialog.is_some(),
        "a blocked Enter keeps the dialog open"
    );
}

#[test]
fn launch_dialog_warn_still_launches() {
    // 39.50 + 0.50 = 40.00 = 80% of $50: Warn, not Block. ⌃S still launches.
    let mut d = single(39.5);
    assert!(d.block_reason().is_none());
    assert_eq!(d.handle_input(&ctrl_s()), LaunchAction::Confirm(None));
}

#[test]
fn launch_dialog_block_uses_the_gate_per_session_rule() {
    // The gate checks each spawn alone against the spend so far, so three
    // sessions at 48.60 spent (48.60 + 0.50 < 50) are not locked here either.
    let mut d = LaunchDialog::new(
        vec![(1, "a".into()), (2, "b".into()), (3, "c".into())],
        LaunchMode::Autonomous,
    );
    d.set_budget(budget(48.6));
    assert!(
        d.block_reason().is_none(),
        "the gate would allow each session"
    );
    d.set_budget(budget(49.8));
    assert!(d.block_reason().is_some(), "49.80 + 0.50 >= 50 blocks");
}

#[test]
fn launch_dialog_multi_is_autonomous_only() {
    // Multi launches go to the queue or one unified session, which run
    // autonomously: the dialog must not promise a chat.
    let issues = vec![(1, "a".into()), (2, "b".into())];
    let mut d = LaunchDialog::new(issues, LaunchMode::ChatOpen);
    assert_eq!(d.mode, LaunchMode::Autonomous, "chat defaults fall back");
    d.handle_input(&key(KeyCode::Tab));
    for code in [KeyCode::Down, KeyCode::Up, KeyCode::Char(' ')] {
        d.handle_input(&key(code));
        assert_eq!(
            d.mode,
            LaunchMode::Autonomous,
            "{code:?} cannot pick a chat mode"
        );
    }
    assert_eq!(d.handle_input(&ctrl_s()), LaunchAction::Confirm(None));
    assert_eq!(d.mode.flags(), (true, false));
}

#[test]
fn launch_dialog_no_budget_never_blocks() {
    let d = LaunchDialog::new(vec![(1, "a".into())], LaunchMode::Autonomous);
    assert!(d.block_reason().is_none());
}

#[test]
fn launch_dialog_mode_keys() {
    let mut d = single(0.0);
    // Typing goes to the instructions while they have focus.
    d.handle_input(&key(KeyCode::Char('j')));
    assert_eq!(d.editor_text(), "j");
    assert_eq!(d.mode, LaunchMode::Autonomous);
    d.handle_input(&key(KeyCode::Tab));
    assert_eq!(d.focus, LaunchFocus::Mode);
    d.handle_input(&key(KeyCode::Down));
    assert_eq!(d.mode, LaunchMode::ChatUntilPr);
    d.handle_input(&key(KeyCode::Down));
    assert_eq!(d.mode, LaunchMode::ChatOpen);
    d.handle_input(&key(KeyCode::Down));
    assert_eq!(d.mode, LaunchMode::Autonomous);
    d.handle_input(&key(KeyCode::Up));
    assert_eq!(d.mode, LaunchMode::ChatOpen);
    d.handle_input(&key(KeyCode::BackTab));
    assert_eq!(d.focus, LaunchFocus::Instructions);
    assert_eq!(d.editor_text(), "j", "mode keys never type");
}

#[test]
fn launch_dialog_enter_is_a_newline_and_ctrl_s_launches() {
    let mut d = single(0.0);
    for c in "  hi".chars() {
        d.handle_input(&key(KeyCode::Char(c)));
    }
    let shift_enter = Event::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT));
    assert_eq!(d.handle_input(&shift_enter), LaunchAction::None);
    assert_eq!(d.editor_text(), "  hi\n");
    // Plain Enter in Instructions is a newline too (#1493).
    assert_eq!(d.handle_input(&key(KeyCode::Enter)), LaunchAction::None);
    assert_eq!(d.editor_text(), "  hi\n\n");
    // ⌃S is the launch chord from any field, and it trims.
    assert_eq!(
        d.handle_input(&ctrl_s()),
        LaunchAction::Confirm(Some("hi".into()))
    );
}

/// #1493: Enter in the Instructions field must never launch (a newline
/// press can spend money); only ⌃S launches from there.
#[test]
fn enter_in_instructions_does_not_launch() {
    let mut d = single(0.0);
    assert_eq!(d.focus, LaunchFocus::Instructions);
    assert_eq!(d.handle_input(&key(KeyCode::Enter)), LaunchAction::None);
    assert_eq!(d.editor_text(), "\n", "Enter is a newline");
    // A locked budget changes nothing: still a newline, never a launch.
    let mut locked = single(49.8);
    assert_eq!(
        locked.handle_input(&key(KeyCode::Enter)),
        LaunchAction::None
    );
    assert_eq!(locked.editor_text(), "\n");
    // The screen forwards no launch either (unlocked: Enter alone must be
    // what keeps it from launching).
    let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
    screen.set_launch_budget(budget(0.0));
    screen.open_launch_overlay_for_selected();
    let action = screen.handle_input(
        &key(KeyCode::Enter),
        crate::tui::navigation::InputMode::Insert,
    );
    assert_eq!(action, ScreenAction::None);
    assert!(screen.launch_dialog.is_some(), "the dialog stays open");
}

/// #1493: `b` runs the fix the banner names — Settings, where
/// `[budget] total_usd` is raised.
#[test]
fn b_opens_budget_fix() {
    let mut locked = single(49.8);
    locked.focus = LaunchFocus::Mode;
    assert_eq!(
        locked.handle_input(&key(KeyCode::Char('b'))),
        LaunchAction::OpenBudgetFix,
        "the banner names `b` while launch is locked"
    );
    // In the Instructions field `b` is a letter, even while locked.
    let mut typing = single(49.8);
    assert_eq!(typing.focus, LaunchFocus::Instructions);
    assert_eq!(
        typing.handle_input(&key(KeyCode::Char('b'))),
        LaunchAction::None
    );
    assert_eq!(typing.editor_text(), "b");
    // Unlocked, `b` is a plain letter in the instructions.
    let mut open = single(0.0);
    assert_eq!(
        open.handle_input(&key(KeyCode::Char('b'))),
        LaunchAction::None
    );
    assert_eq!(open.editor_text(), "b");
    // The screen sends the fix up as Settings › Budget (from the Mode stop).
    let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
    screen.set_launch_budget(budget(49.8));
    screen.open_launch_overlay_for_selected();
    screen.handle_input(
        &key(KeyCode::Tab),
        crate::tui::navigation::InputMode::Insert,
    );
    let action = screen.handle_input(
        &key(KeyCode::Char('b')),
        crate::tui::navigation::InputMode::Insert,
    );
    assert_eq!(action, ScreenAction::OpenBudgetSettings);
    assert!(
        screen.launch_dialog.is_some(),
        "the dialog stays open behind Settings"
    );
}

/// #1493: opening the dialog seeds the readiness line from the full issue
/// (milestone number + DOR section count).
#[test]
fn open_launch_seeds_the_readiness_line() {
    let mut full = issue(42, "Ready to launch");
    full.body = "## Overview\nworks\n\
                 ## Expected Behavior\nlaunches\n\
                 ## Acceptance Criteria\n- [x] dialog opens\n\
                 ## Files to Modify\nlaunch_dialog\n\
                 ## Test Hints\nnone\n\
                 ## Blocked By\n\n- None\n\
                 ## Definition of Done\ngate green\n"
        .to_string();
    let mut screen = IssueBrowserScreen::new(vec![full]);
    screen.open_launch_overlay_for_selected();
    let d = screen.launch_dialog.as_ref().unwrap();
    let r = d
        .readiness
        .as_ref()
        .expect("readiness seeded from the issue");
    assert_eq!(r.dor, Some((7, 7)));
    assert_eq!(r.milestone, None, "the fixture issue has no milestone");
}

#[test]
fn launch_dialog_ctrl_u_toggles_unified_only_for_multi() {
    let ctrl_u = Event::Key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    let mut d = single(0.0);
    d.handle_input(&ctrl_u);
    assert!(!d.unified_pr);
    let mut m = LaunchDialog::new(
        vec![(1, "a".into()), (2, "b".into())],
        LaunchMode::Autonomous,
    );
    assert_eq!(m.sessions(), 2);
    m.handle_input(&ctrl_u);
    assert!(m.unified_pr);
    assert_eq!(m.sessions(), 1);
}

/// #1681: the button row names the key that launches in the current focus:
/// `⌃S Launch` while Instructions has focus (Enter is a newline there),
/// `⏎ Launch` only outside it.
#[test]
fn launch_dialog_row_matches_focus() {
    // Unlocked: the row names the key that launches in each focus.
    let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
    screen.set_launch_budget(budget(0.0));
    screen.open_launch_overlay_for_selected();
    let text = render_screen(&mut screen);
    assert!(text.contains("⌃S Launch"), "{text}");
    assert!(!text.contains("⏎ Launch"), "{text}");
    screen.handle_input(
        &key(KeyCode::Tab),
        crate::tui::navigation::InputMode::Insert,
    );
    let text = render_screen(&mut screen);
    assert!(text.contains("⏎ Launch"), "{text}");
    assert!(!text.contains("⌃S Launch"), "{text}");
    // Locked: the row names no launch key at all (they do nothing).
    let mut locked = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
    locked.set_launch_budget(budget(49.8));
    locked.open_launch_overlay_for_selected();
    let text = render_screen(&mut locked);
    // Any case: the old locked row drew a dimmed `⏎ launch`.
    let lower = text.to_lowercase();
    assert!(!lower.contains("⌃s launch"), "{text}");
    assert!(!lower.contains("⏎ launch"), "{text}");
    assert!(text.contains("⊘ locked:"), "{text}");
}

/// #1681: footer and button row never name different keys for the same
/// action: the row's launch key matches `footer_hints`' launch key for
/// every focus and lock state, and a locked dialog names none.
#[test]
fn launch_dialog_footer_row_consistent() {
    for spent in [0.0f64, 49.8] {
        for focused in [false, true] {
            let mut d = single(spent);
            d.focus = if focused {
                LaunchFocus::Instructions
            } else {
                LaunchFocus::Mode
            };
            let hints = d.footer_hints();
            // The footer's launch keys: `⌃S` from any field, `Enter` only
            // outside the Instructions field, none when locked.
            let footer_launch: Vec<&str> = hints
                .iter()
                .filter(|(_, label)| *label == "Launch")
                .map(|(k, _)| *k)
                .collect();
            let locked = d.block_reason().is_some();
            // The key the row names, as the footer spells it.
            let expected: Option<&str> = if locked {
                None
            } else if focused {
                Some("⌃S")
            } else {
                Some("Enter")
            };
            if let Some(k) = expected {
                assert!(footer_launch.contains(&k), "footer {hints:?} must name {k}");
            } else {
                assert!(
                    !footer_launch.contains(&"Enter"),
                    "locked footer {hints:?} must not name Enter"
                );
            }
            // The rendered row names exactly that key.
            let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash")]);
            screen.set_launch_budget(budget(spent));
            screen.open_launch_overlay_for_selected();
            if focused {
                // the dialog opens with Instructions focus; otherwise Tab once.
            } else {
                screen.handle_input(
                    &key(KeyCode::Tab),
                    crate::tui::navigation::InputMode::Insert,
                );
            }
            let text = render_screen(&mut screen);
            match expected {
                Some("⌃S") => {
                    assert!(text.contains("⌃S Launch"), "{text}");
                    assert!(!text.contains("⏎ Launch"), "{text}");
                }
                Some("Enter") => {
                    assert!(text.contains("⏎ Launch"), "{text}");
                    assert!(!text.contains("⌃S Launch"), "{text}");
                }
                None => {
                    let lower = text.to_lowercase();
                    assert!(
                        !lower.contains("⌃s launch"),
                        "locked row names no launch key: {text}"
                    );
                    assert!(!lower.contains("⏎ launch"), "{text}");
                }
                _ => unreachable!("only ⌃S/Enter/None expected"),
            }
        }
    }
}

#[test]
fn launch_dialog_single() {
    let mut screen = IssueBrowserScreen::new(vec![issue(42, "Fix crash on resume")]);
    screen.set_launch_budget(budget(12.0));
    screen.open_launch_overlay_for_selected();
    let text = render_screen(&mut screen);
    assert!(text.contains(".maestro/worktrees/issue-42  branch maestro/issue-42"));
    assert!(text.contains("$12.00 of $50.00 spent"));
    insta::assert_snapshot!(text);
}

#[test]
fn launch_dialog_multi() {
    let issues = vec![
        issue(1, "Add login"),
        issue(2, "Fix crash"),
        issue(3, "Add logout"),
    ];
    let mut screen = IssueBrowserScreen::new(issues);
    screen.set_launch_budget(budget(12.0));
    for _ in 0..3 {
        screen.handle_input(
            &key(KeyCode::Char(' ')),
            crate::tui::navigation::InputMode::Normal,
        );
        screen.handle_input(
            &key(KeyCode::Char('j')),
            crate::tui::navigation::InputMode::Normal,
        );
    }
    screen.handle_input(
        &key(KeyCode::Enter),
        crate::tui::navigation::InputMode::Normal,
    );
    let text = render_screen(&mut screen);
    assert!(text.contains("3 worktrees .maestro/worktrees/issue-{1,2,3}"));
    assert!(text.contains("est ≥ $0.50 each"));
    assert!(text.contains("single issue only"), "{text}");
    assert!(!text.contains("opens the chat screen"), "{text}");
    insta::assert_snapshot!(text);
}

/// #1262 ratchet: Issues launches through this dialog; the old overlay type
/// is gone from the crate source (the `rg` check in the issue stays empty).
#[test]
fn issue_prompt_overlay_is_gone() {
    fn walk(dir: &std::path::Path, needle: &str, hits: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, needle, hits);
            } else if path.extension().is_some_and(|e| e == "rs")
                && std::fs::read_to_string(&path).is_ok_and(|s| s.contains(needle))
            {
                hits.push(path.display().to_string());
            }
        }
    }
    let needle = concat!("IssuePrompt", "Overlay");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    walk(&src, needle, &mut hits);
    assert!(hits.is_empty(), "{needle} is back in: {hits:?}");
}
