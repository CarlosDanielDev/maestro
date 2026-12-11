//! #1755: TUI totals never read `$0.00` for spend maestro cannot price.
//! The Cost screen's Spent tile (`+ $? from N unpriced`, §02.14) is the
//! rule; the status bar, the Home budget chip and the Tokens Spent tile
//! follow it.

use super::usage::{draw, empty_app, press, session, text, tokens, usage_app};
use crate::session::types::SessionStatus;

/// One session, on an unpriced model, and nothing priced spent.
fn only_unpriced() -> crate::tui::app::App {
    let mut app = empty_app();
    let mut s = session(
        1755,
        SessionStatus::Running,
        "glm-4.5-air",
        0.0,
        tokens(10, 10, 0, 0),
    );
    s.cost_unknown = true;
    app.pool.enqueue(s);
    super::promote(&mut app);
    app.total_cost = 0.0;
    app
}

#[tokio::test]
async fn status_bar_all_unpriced_reads_unknown_not_zero() {
    let mut app = only_unpriced();
    app.budget_enforcer = None;
    let screen = text(&draw(&mut app, 120, 40));
    let bar = screen.lines().next().unwrap_or_default();
    assert!(bar.contains("$? spent"), "{bar}");
    assert!(!bar.contains("$0.00"), "{bar}");
}

#[tokio::test]
async fn status_bar_mixed_spend_adds_unknown_to_cap() {
    let mut app = usage_app();
    app.budget_enforcer = Some(crate::budget::BudgetEnforcer::new(5.0, 50.0, 80));
    let screen = text(&draw(&mut app, 160, 40));
    let bar = screen.lines().next().unwrap_or_default();
    assert!(bar.contains("$6.42 + $?/50"), "{bar}");
}

#[test]
fn home_budget_chip_adds_unknown_spend() {
    let mut app = usage_app();
    app.budget_enforcer = Some(crate::budget::BudgetEnforcer::new(5.0, 50.0, 80));
    let view = app.mission_view(chrono::Utc::now());
    assert_eq!(view.budget[0].value, "$6.42 + $?/$50.00");
    let mut app = only_unpriced();
    app.budget_enforcer = None;
    assert_eq!(app.mission_view(chrono::Utc::now()).budget[0].value, "$?");
}

#[tokio::test]
async fn tokens_spent_tile_names_unpriced_sessions() {
    let mut app = usage_app();
    press(&mut app, 't').await;
    let screen = text(&draw(&mut app, 160, 40));
    assert!(screen.contains("+ $? from 1 unpriced"), "{screen}");
}
