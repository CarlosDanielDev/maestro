//! Snapshot tests for the free-form prompt screen (#1271, design §02.10).
//!
//! Pins the composer with the Run settings strip under it: issue link,
//! mode with its consequence, agent and model, where, and cost.

use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use crate::tui::screens::{PromptInputScreen, Screen};
use crate::tui::theme::Theme;
use crate::tui::widgets::launch_dialog::LaunchBudget;

/// Regular breakpoint (`ds::breakpoint`: 100–149 columns).
const W: u16 = 100;
const H: u16 = 28;

fn render(screen: &mut PromptInputScreen) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(W, H)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    terminal
}

#[test]
fn prompt_composer_regular() {
    let mut screen = PromptInputScreen::new().with_launch_defaults((true, false));
    screen.set_editor_text("Fix the flaky login test in #10 and #11");
    screen.refresh_detected_refs();
    screen.set_run_context(
        LaunchBudget {
            model: "opus".into(),
            per_session_usd: 5.0,
            total_usd: 50.0,
            alert_threshold_pct: 80,
            spent: 12.0,
        },
        "claude".into(),
    );
    let terminal = render(&mut screen);
    let rendered = format!("{:?}", terminal.backend());
    for row in ["Run settings", "Issue", "Mode", "Agent", "Where", "Cost"] {
        assert!(rendered.contains(row), "missing {row}:\n{rendered}");
    }
    assert_snapshot!(terminal.backend());
}
