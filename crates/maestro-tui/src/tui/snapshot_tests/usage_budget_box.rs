//! #1689: the Budget box at the smallest supported size (80x24) — the
//! "What happens" header is never shown without a threshold row under it.

use super::usage::{draw, press, usage_app};
use insta::assert_snapshot;

/// The Budget box never shows the "What happens" header without at least
/// one threshold row under it. With the default chrome (mascot + activity
/// log) at 80x24 the box is truncated to `Spent`, the bar and the header —
/// the header must be omitted so a threshold row shows instead.
#[tokio::test]
async fn usage_box_omits_header_without_rows() {
    let box_lines = |text: &str| -> Vec<String> {
        text.lines()
            .skip_while(|l| !l.contains("Budget · this run"))
            .take_while(|l| l.contains("Budget · this run") || l.contains('│'))
            .map(str::to_string)
            .collect()
    };
    let mut app = usage_app();
    // The default chrome (mascot + activity log) shrinks the body the way
    // the reported 80x24 environment does: the Budget box gets 5 rows.
    app.show_mascot = true;
    app.show_activity_log = true;
    press(&mut app, 'c').await;

    // 80x24: room for `Spent`, the bar and one threshold row — no header.
    let short = box_lines(&draw(&mut app, 80, 24).backend().to_string());
    assert!(
        short.iter().all(|l| !l.contains("What happens")),
        "header without room for a row at 80x24: {short:?}"
    );
    assert!(
        short.iter().any(|l| l.contains("banner + log line")),
        "no threshold row either at 80x24: {short:?}"
    );
    // Taller terminal: the header stays, with rows under it.
    let tall = box_lines(&draw(&mut app, 90, 30).backend().to_string());
    assert!(
        tall.iter().any(|l| l.contains("What happens")),
        "header dropped even with room: {tall:?}"
    );
    assert!(tall.iter().any(|l| l.contains("one session")));
}

/// The whole Cost screen at 80x24 — the smallest supported size — with the
/// default chrome (mascot + activity log on), as a user first opens it.
#[tokio::test]
async fn usage_box_80x24_snapshot() {
    let mut app = usage_app();
    app.show_mascot = true;
    app.show_activity_log = true;
    press(&mut app, 'c').await;
    assert_snapshot!(draw(&mut app, 80, 24).backend());
}
