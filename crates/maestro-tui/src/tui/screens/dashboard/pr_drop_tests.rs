//! #1844: every stuck pending PR has a way out from its row. `D D` drops
//! it (also after a restart), `⏎ ⏎` retries only when the error can
//! change, and the restore log line, the row and the Write to GitHub
//! panel name the same keys.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use crate::provider::github::types::{PendingPr, PendingPrStatus, awaiting_pending_pr};
use crate::session::worktree::MockWorktreeManager;
use crate::state::store::StateStore;
use crate::state::types::MaestroState;
use crate::tui::app::{App, TuiMode};
use crate::tui::input_handler::handle_key;

async fn press(app: &mut App, code: KeyCode) {
    handle_key(app, KeyEvent::new(code, KeyModifiers::NONE)).await;
}

fn draw(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    format!("{}", terminal.backend())
}

/// The #1844 entry: three identical "No commits between" refusals.
fn stopped(issue: u64) -> PendingPr {
    let mut p = awaiting_pending_pr(issue);
    p.status = PendingPrStatus::PermanentlyFailed;
    for _ in 0..3 {
        p.last_errors.push_back(format!(
            "pull request create failed: GraphQL: No commits between main and maestro/issue-{issue} (createPullRequest)"
        ));
    }
    p
}

/// An app started on a state file that holds `prs`, on the Dashboard.
fn restart(path: &Path) -> App {
    let mut app = App::new(
        StateStore::new(path.to_path_buf()),
        3,
        Box::new(MockWorktreeManager::new()),
        "bypassPermissions".into(),
        vec![],
    );
    app.tui_mode = TuiMode::Dashboard;
    app.gh_auth_ok = true;
    app
}

fn seeded(prs: Vec<PendingPr>) -> PathBuf {
    let path = std::env::temp_dir().join(format!("pr-drop-1844-{}.json", uuid::Uuid::new_v4()));
    let state = MaestroState {
        pending_prs: prs,
        ..Default::default()
    };
    StateStore::new(path.clone()).save(&state).expect("seed");
    path
}

fn restore_line(app: &App) -> String {
    (app.activity_log.entries().iter())
        .find(|e| e.session_label == "#orphan-prs" && e.message.contains("restored"))
        .map(|e| e.message.clone())
        .expect("restore line")
}

#[tokio::test]
async fn permanently_failed_pending_pr_can_be_dismissed_and_is_not_restored() {
    let path = seeded(vec![stopped(135)]);
    let mut app = restart(&path);
    draw(&mut app);
    let t0 = Instant::now();
    app.screen_state.dashboard.clock = Some(t0);

    // One D only arms: nothing is dropped yet.
    press(&mut app, KeyCode::Char('D')).await;
    assert_eq!(app.pending_prs.len(), 1, "one D must not drop");
    let out = draw(&mut app);
    assert!(out.contains("press D again"), "{out}");

    // Any other key cancels; D then arms again.
    press(&mut app, KeyCode::Esc).await;
    press(&mut app, KeyCode::Char('D')).await;
    assert_eq!(app.pending_prs.len(), 1, "Esc cancelled, so this D arms");

    // The second D within the window drops it.
    press(&mut app, KeyCode::Char('D')).await;
    assert!(app.pending_prs.is_empty(), "D D drops the stopped PR");
    assert!(
        (app.activity_log.entries().iter())
            .any(|e| e.session_label == "#135" && e.message.contains("dropped")),
        "the drop is logged"
    );

    // It does not come back on the next start.
    let app = restart(&path);
    assert!(app.pending_prs.is_empty(), "not restored after a restart");
}

#[tokio::test]
async fn stuck_pending_pr_hints_agree() {
    let path = seeded(vec![stopped(135), awaiting_pending_pr(7)]);
    let mut app = restart(&path);
    let line = restore_line(&app);

    // The stopped PR: drop only, never a retry.
    let out = draw(&mut app);
    assert!(line.contains("#135 (D D drop)"), "{line}");
    assert!(!line.contains("⏎ twice"), "{line}");
    let row = (out.lines())
        .find(|l| l.contains("#135") && l.contains("stopped"))
        .expect("row");
    assert!(row.contains("D D drop"), "{row}");
    assert!(
        !row.contains("manual 0/5"),
        "no retries left to count: {row}"
    );
    assert!(!row.contains("retry"), "{row}");
    assert!(out.contains("keys  D D drop"), "{out}");
    assert!(!out.contains("re-run the issue from Home"), "{out}");
    // ⏎ ⏎ does nothing on it, as the panel says; D D drops it.
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Enter).await;
    let p135 = |app: &App| {
        app.pending_prs
            .iter()
            .find(|p| p.issue_number == 135)
            .cloned()
    };
    assert_eq!(p135(&app).unwrap().manual_retry_count, 0);
    press(&mut app, KeyCode::Char('D')).await;
    press(&mut app, KeyCode::Char('D')).await;
    assert!(p135(&app).is_none(), "D D works");

    // The PR that can still change: retry and drop, on every surface.
    assert!(line.contains("#7 (⏎ ⏎ retry · D D drop)"), "{line}");
    let out = draw(&mut app);
    let row = (out.lines())
        .find(|l| l.contains("#7") && l.contains("needs retry"))
        .expect("row");
    assert!(row.contains("⏎ ⏎ retry · D D drop"), "{row}");
    assert!(out.contains("keys  ⏎ ⏎ retry · D D drop"), "{out}");
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.pending_prs[0].manual_retry_count, 1, "⏎ ⏎ retries");
}

/// With the manual retries used up, `⏎ ⏎` is no longer offered (it would
/// only stop the entry), and the row stays locked: the drop is left.
#[test]
fn used_up_manual_retries_offer_only_the_drop() {
    use crate::provider::github::types::PENDING_PR_MANUAL_RETRY_LIFETIME_CAP as CAP;
    use crate::tui::app::pr_retry::pending_pr_keys;
    let mut p = awaiting_pending_pr(9);
    p.manual_retry_count = CAP - 1;
    assert_eq!(pending_pr_keys(&p), "⏎ ⏎ retry · D D drop");
    assert_eq!(super::pr_lock_reason(&p), None);
    p.manual_retry_count = CAP;
    assert_eq!(pending_pr_keys(&p), "D D drop");
    assert!(super::pr_lock_reason(&p).is_some());
}
