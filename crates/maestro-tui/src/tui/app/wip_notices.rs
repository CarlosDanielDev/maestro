//! #1746: a session end that saved uncommitted work as WIP, or kept a
//! worktree it could not save, says so in the activity log. A kept
//! worktree is a warning, so screens without the log pane show it as a
//! toast too.

use super::App;
use crate::tui::activity_log::LogLevel;

impl App {
    /// Move the pool's WIP notices into the activity log.
    pub(super) fn log_wip_notices(&mut self) {
        for notice in self.pool.take_wip_notices() {
            let label = notice
                .issue
                .map_or_else(|| "WORKTREE".to_string(), |n| format!("#{n}"));
            let level = if notice.kept {
                LogLevel::Warn
            } else {
                LogLevel::Info
            };
            self.activity_log.push_simple(label, notice.text, level);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::session::transition::TransitionReason;
    use crate::session::types::{Session, SessionStatus};
    use crate::session::worktree::GitWorktreeManager;
    use crate::state::store::StateStore;
    use crate::tui::activity_log::LogLevel;
    use crate::tui::app::App;

    fn git(dir: &Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git must be on PATH")
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    /// A killed session whose uncommitted file cannot be committed (a
    /// pre-commit hook refuses) keeps its worktree, and the activity log
    /// warns about it.
    #[test]
    fn kept_worktree_is_a_warning_in_the_activity_log() {
        let repo = tempfile::tempdir().expect("tempdir");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "ci@example.com"],
            &["config", "user.name", "CI"],
            &["commit", "-q", "--allow-empty", "-m", "init"],
        ] {
            git(repo.path(), args);
        }
        let hooks = repo.path().join(".git").join("refuse-hooks");
        std::fs::create_dir_all(&hooks).expect("mkdir");
        std::fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").expect("hook");
        let chmod = std::process::Command::new("chmod")
            .arg("+x")
            .arg(hooks.join("pre-commit"))
            .status();
        assert!(chmod.expect("chmod").success());
        git(
            repo.path(),
            &["config", "core.hooksPath", &hooks.to_string_lossy()],
        );
        let store = StateStore::new(repo.path().join("state-1746.json"));
        let worktrees = Box::new(GitWorktreeManager::new(repo.path().to_path_buf()));
        let mut app = App::new(store, 3, worktrees, "bypassPermissions".into(), vec![]);
        let session = Session::new("p".into(), "opus".into(), "o".into(), Some(1746), None);
        let id = session.id;
        app.pool.enqueue(session);
        let _ = app.pool.try_promote();
        let managed = app.pool.get_active_mut(id).expect("active");
        let worktree = managed.worktree_path.clone().expect("a real worktree");
        std::fs::write(worktree.join("work.txt"), "agent work\n").expect("write");
        for (to, why) in [
            (SessionStatus::Spawning, TransitionReason::Promoted),
            (SessionStatus::Running, TransitionReason::Spawned),
            (SessionStatus::Killed, TransitionReason::UserKill),
        ] {
            managed.session.transition_to(to, why).expect("transition");
        }
        assert!(app.pool.finalize(id));

        app.log_wip_notices();

        let entry = (app.activity_log.entries().iter())
            .find(|e| e.message.starts_with("kept worktree "))
            .expect("the kept worktree is logged");
        assert_eq!(entry.session_label, "#1746");
        assert_eq!(entry.level, LogLevel::Warn);
        assert!(worktree.join("work.txt").exists(), "nothing is lost");
    }
}
