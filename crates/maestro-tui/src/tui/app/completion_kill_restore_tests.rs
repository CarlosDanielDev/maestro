//! #1816 round 3: a Kill survives a restart. A completion of a killed
//! session that is still pending at quit is saved with the Kill, and the
//! next start drops it instead of running its gates, push and PR.

#![cfg(test)]

use super::App;
use super::completion_kill_tests::{
    app_with_slow_gate, complete, github_writes, pushes, retrying_pair, serving_issue_18,
};
use super::completion_off_loop_tests::{config_with_gate_command, drive_until_applied};
use crate::git::MockGitOps;
use crate::provider::github::client::mock::MockGitHubClient;
use crate::session::worktree::MockWorktreeManager;
use crate::state::store::StateStore;
use std::sync::Arc;

#[tokio::test]
async fn restored_completion_of_killed_session_does_not_push() {
    let wt = tempfile::tempdir().unwrap();
    let (mut app, _, _, _) = app_with_slow_gate(wt.path());
    let (parent, _child) = retrying_pair(&mut app);
    complete(&mut app, 18, parent, wt.path());
    // Killed before its job ran, then the user quits.
    app.kill_selected_session(parent).await;
    crate::tui::save_on_exit(&mut app).expect("saved");

    // Restart: a new App loads the saved state.
    let path = wt.path().join("state-1816.json");
    let saved = app.store.load().expect("saved state");
    StateStore::new(path.clone()).save(&saved).expect("copied");
    let git = MockGitOps::new().with_commits_ahead(true);
    let (amends, commits) = (
        Arc::clone(&git.amend_calls),
        Arc::clone(&git.commit_and_push_calls),
    );
    let mut restored = App::new(
        StateStore::new(path),
        3,
        Box::new(MockWorktreeManager::new()),
        "bypassPermissions".into(),
        vec![],
    )
    .with_git_ops(Box::new(git));
    let mut config = config_with_gate_command("true");
    config.github.auto_pr = true;
    restored.config = Some(config);
    let github = serving_issue_18(MockGitHubClient::new());
    restored.github_client = Some(Arc::new(github.clone()));
    restored.gh_auth_ok = true;

    restored.check_completions().await.unwrap();
    drive_until_applied(&mut restored).await;

    assert_eq!(
        pushes(&amends, &commits),
        0,
        "nothing pushed after the restart"
    );
    assert_eq!(github_writes(&github), 0, "no label or PR call either");
    assert!(
        restored.pending_issue_completions.is_empty(),
        "the killed completion is dropped, not kept for later"
    );
    assert!(
        (restored.activity_log.entries().iter())
            .any(|e| e.message.contains("killed before the restart")),
        "the drop is named in the activity log"
    );
}
