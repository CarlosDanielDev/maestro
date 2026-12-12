//! #1848: when `git worktree add` fails, the session is Errored before
//! any spawn, the git error is on screen, and nothing runs in the
//! project root.

use std::sync::Arc;

use crate::agent_provider::test_fakes::ScriptedProvider;
use crate::session::types::{Session, SessionStatus};
use crate::session::worktree::MockWorktreeManager;
use crate::state::store::StateStore;
use crate::tui::activity_log::LogLevel;
use crate::tui::app::App;

fn app_whose_worktrees_fail(name: &str) -> App {
    let store =
        StateStore::new(std::env::temp_dir().join(format!("{name}-{}.json", uuid::Uuid::new_v4())));
    let worktrees = MockWorktreeManager::new();
    worktrees.set_create_error(true);
    App::new(store, 3, Box::new(worktrees), "default".into(), vec![])
}

fn logged_error(app: &App, needle: &str) -> bool {
    app.activity_log
        .entries()
        .iter()
        .any(|e| e.level == LogLevel::Error && e.message.contains(needle))
}

#[tokio::test]
async fn worktree_create_failure_fails_session_before_spawn() {
    let mut app = app_whose_worktrees_fail("issue-1848-spawn");
    let provider = Arc::new(ScriptedProvider::new(Vec::new()));
    app.pool.set_provider(provider.clone());
    let session = Session::new(
        "probe".into(),
        "opus".into(),
        "orchestrator".into(),
        Some(1848),
        None,
    );
    let id = session.id;

    app.add_session(session).await.expect("add_session");
    app.check_completions().await.expect("tick");
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    assert!(provider.requests.lock().unwrap().is_empty(), "zero spawns");
    let session = app.pool.get_session(id).expect("session shown");
    assert_eq!(session.status, SessionStatus::Errored);
    assert_eq!(session.cost_usd, 0.0, "zero cost");
    assert!(
        logged_error(&app, "mock: create error"),
        "git error on screen"
    );
}

#[test]
fn interaction_worktree_failure_opens_no_chat() {
    let mut app = app_whose_worktrees_fail("issue-1848-chat");

    crate::tui::screen_dispatch::open_interaction_session(&mut app, 1848, false, None);

    assert_eq!(app.pool.interaction_count(), 0);
    assert!(app.screen_state.interaction_screen.is_none());
    assert!(
        logged_error(&app, "mock: create error"),
        "git error on screen"
    );
}
