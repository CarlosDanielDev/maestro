//! Snapshot of tool rows and the per-turn cost in the Interaction
//! transcript (#1293): one row per tool call with its status, and the cost
//! the provider reported on the finished turn's bottom border.

use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use crate::session::interaction::{ToolCall, ToolStatus, TurnRecord, TurnRole};
use crate::tui::screens::{InteractionScreen, Screen};
use crate::tui::theme::Theme;
use chrono::{TimeZone, Utc};

fn turn(role: TurnRole, content: &str, finished: bool) -> TurnRecord {
    let at = Utc.with_ymd_and_hms(2026, 1, 1, 9, 0, 0).unwrap();
    TurnRecord {
        role,
        content: content.to_string(),
        started_at: at,
        finished_at: finished.then_some(at),
        tools: Vec::new(),
        cost_usd: None,
    }
}

fn call(name: &str, arg: &str, status: ToolStatus) -> ToolCall {
    ToolCall {
        name: name.to_string(),
        arg: arg.to_string(),
        status,
    }
}

#[test]
fn interaction_turn_tools() {
    let mut done = turn(TurnRole::Agent, "Tests fail on one case.", true);
    done.tools = vec![
        call("Read", "src/main.rs", ToolStatus::Ok),
        call("Bash", "cargo test", ToolStatus::Err),
        call("Edit", "src/lib.rs", ToolStatus::Running),
    ];
    done.cost_usd = Some(0.42);
    let mut live = turn(TurnRole::Agent, "Fixing it now.", false);
    live.tools = vec![
        call("Edit", "src/lib.rs", ToolStatus::Ok),
        call("Bash", "cargo test", ToolStatus::Running),
    ];
    let mut screen = InteractionScreen::with_history(vec![
        turn(TurnRole::User, "Run the tests", true),
        done,
        turn(TurnRole::User, "Fix the failing case", true),
        live,
    ]);

    let mut terminal = Terminal::new(TestBackend::new(100, 36)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let rendered = format!("{:?}", terminal.backend());
    for text in ["✓ Read", "✗ Bash", "Edit  src/lib.rs", "reported $0.42"] {
        assert!(rendered.contains(text), "missing {text:?}:\n{rendered}");
    }

    let mut settings = insta::Settings::clone_current();
    settings.add_filter(r"· \d{2}:\d{2} ", "· HH:MM ");
    settings.bind(|| assert_snapshot!(terminal.backend()));
}
