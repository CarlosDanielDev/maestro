//! #1453: one report for a failed `ManagedSession::spawn`.

use super::App;
use crate::tui::activity_log::LogLevel;

impl App {
    /// A spawn error (the session state machine refusing `Spawning`, or
    /// any other) is never silent. The ERR entry shows in the Activity
    /// pane, and off the log screens it raises an error toast (#1263).
    pub(crate) fn report_spawn_failure(&mut self, label: String, err: &anyhow::Error) {
        tracing::warn!(session = %label, error = %err, "spawn failed");
        self.activity_log
            .push_simple(label, format!("Spawn failed: {err}"), LogLevel::Error);
    }

    /// #1848: a session that failed before spawn (its worktree could not
    /// be created) shows its git error as an ERR entry; `--once` has no
    /// screen, so it goes to stderr too.
    pub(crate) fn log_start_failures(&mut self) {
        for (id, text) in self.pool.take_start_failures() {
            let label = (self.pool.get_session(id))
                .map(super::helpers::session_label)
                .unwrap_or_else(|| "SESSION".to_string());
            if self.once_mode {
                eprintln!("error: {label}: {text}");
            }
            self.activity_log.push_simple(label, text, LogLevel::Error);
        }
    }
}

#[cfg(test)]
#[path = "spawn_state_tests.rs"]
mod spawn_state_tests;

#[cfg(test)]
#[path = "start_failure_tests.rs"]
mod start_failure_tests;
