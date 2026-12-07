//! #1691: keys named in an empty state must be bound on the same screen.

use super::super::*;
use super::render;
use crate::tui::screens::test_helpers::key_event;
use chrono::Utc;

/// #1691: every key an empty state names must be bound on this screen.
/// Renders Stats with no recent activity, collects the `[..]` keys from the
/// empty-state hint, and verifies each one is actually handled here.
#[test]
fn empty_state_keys_have_handlers() {
    let screen = || {
        let mut s = ProjectStatsScreen::new();
        s.local = Section::Ready {
            value: LocalStats::default(),
            fetched_at: Utc::now(),
        };
        s
    };

    let text = render(&mut screen(), 100, 30);
    let keys: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("Press ["))
        .flat_map(|l| {
            let mut out = Vec::new();
            let mut rest = l;
            while let Some(open) = rest.find('[') {
                let after = &rest[open + 1..];
                match after.find(']') {
                    Some(close) if close > 0 => {
                        out.push(&after[..close]);
                        rest = &after[close + 1..];
                    }
                    _ => break,
                }
            }
            out
        })
        .collect();
    assert!(!keys.is_empty(), "empty state names no key:\n{text}");

    for key in keys {
        match key {
            "Esc" => {
                let mut s = screen();
                assert_eq!(
                    s.handle_input(&key_event(KeyCode::Esc), InputMode::Normal),
                    ScreenAction::Pop,
                    "Esc named in empty state does not pop Stats\n{text}"
                );
            }
            "j" | "k" | "Down" | "Up" => {
                // Scroll keys are exercised by j_does_not_scroll_past_end /
                // k_does_not_scroll_below_zero; presence here is enough.
            }
            other => panic!("empty state names key [{other}] with no handler on Stats:\n{text}"),
        }
    }
}
