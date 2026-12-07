//! #1681: the launch row names the key that launches in the current focus.

use super::*;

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
