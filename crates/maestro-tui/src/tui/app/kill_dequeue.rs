//! #1556: Kill on a queued session removes it the way its dialog said.

use crate::session::pool::Dequeued;
use crate::tui::app::App;
use crate::tui::app::helpers::session_label;
use crate::tui::ds::status_bar::Place;
use crate::tui::ds::toast::{Severity, Toast};

impl App {
    /// #1556: take a queued `session_id` out of the queue the way its open
    /// dialog said ([`SessionPool::dequeue_as_shown`]); a dialog this app
    /// did not open reads the pool's answer now. A worktree kept against
    /// the pool's answer, or one git failed to remove, gets a toast: the
    /// log alone is not enough. `None` when the session is not queued;
    /// `Some(false)` when it is queued but cannot become `Killed`.
    ///
    /// [`SessionPool::dequeue_as_shown`]: crate::session::pool::SessionPool::dequeue_as_shown
    pub(crate) fn dequeue_as_shown(&mut self, session_id: uuid::Uuid) -> Option<bool> {
        let shown = match self.screen_state.kill_teardown_shown.take() {
            Some((id, shown)) if id == session_id => shown,
            _ => self.pool.dequeue_tears_down(session_id),
        };
        if self.place_of(session_id) != Some(Place::Queued) {
            return None;
        }
        let session = self.pool.get_session(session_id);
        let label = session.map_or_else(|| "The session".to_string(), session_label);
        let path = session.and_then(|s| s.worktree_path.clone());
        let status = session.map(|s| s.status.label().to_lowercase());
        let Some(outcome) = self.pool.dequeue_as_shown(session_id, shown) else {
            // Its status changed after the dialog opened: say why it stays.
            let status = status.unwrap_or_default();
            let text = format!("{label} is {status}: it cannot be killed, it stays in the queue");
            self.push_toast(Toast::new(Severity::Info, text), std::time::Instant::now());
            return Some(false);
        };
        let path = path.map_or_else(|| "its worktree".to_string(), |p| p.display().to_string());
        let toast = match outcome {
            Dequeued::Untouched | Dequeued::Removed => return Some(true),
            Dequeued::KeptAsShown => Toast::new(
                Severity::Warn,
                format!(
                    "{label} left the queue; its worktree was kept, as the dialog said: {path}"
                ),
            ),
            Dequeued::RemoveFailed => Toast::new(
                Severity::Error,
                format!("{label} left the queue, but git could not remove its worktree: {path}"),
            ),
        };
        self.push_toast(toast, std::time::Instant::now());
        Some(true)
    }

    /// The user's confirmed Kill of `session_id`: a queued session leaves
    /// the queue the way its dialog said (#1556), an active one is stopped
    /// with its running retries (#1753), returned for the activity log.
    pub(crate) async fn kill_with_retries(
        &mut self,
        session_id: uuid::Uuid,
    ) -> (anyhow::Result<bool>, Vec<(String, u32)>) {
        let retries = self.retries_stopped_by_kill(session_id);
        let stopped = self.sessions_stopped_by_kill(session_id);
        let killed = match self.dequeue_as_shown(session_id) {
            Some(done) => Ok(done),
            None => self.pool.kill_session(session_id).await,
        };
        if matches!(killed, Ok(true)) {
            // #1816: their completion jobs stop too.
            (self.completion_kills.lock())
                .unwrap_or_else(|e| e.into_inner())
                .extend(stopped);
        }
        (killed, retries)
    }

    /// #1816: a confirmed Kill ended `session` (`None`: a completion
    /// restored after a restart, never stopped here).
    pub(crate) fn completion_was_killed(&self, session: Option<uuid::Uuid>) -> bool {
        crate::tui::app::completion_job::KillSwitch::new(&self.completion_kills, session).is_set()
    }

    /// #1816: the sessions a Kill on `session_id` ends, read before the
    /// Kill: the session, its retries ([`SessionPool::retries_of`]), and
    /// the `Retrying` parent it is a retry of. They share one worktree.
    /// Other sessions of the issue keep running and keep their jobs.
    ///
    /// [`SessionPool::retries_of`]: crate::session::pool::SessionPool::retries_of
    fn sessions_stopped_by_kill(&self, session_id: uuid::Uuid) -> Vec<uuid::Uuid> {
        let parents = (self.pool.all_sessions().into_iter())
            .filter(|s| s.status == crate::session::types::SessionStatus::Retrying)
            .filter(|s| self.pool.retries_of(s.id).contains(&session_id))
            .map(|s| s.id);
        let mut ids = vec![session_id];
        ids.extend(self.pool.retries_of(session_id));
        ids.extend(parents);
        ids
    }

    /// #1753: the retries a Kill on `session_id` stops with it
    /// ([`SessionPool::retries_of`]), as (label, retry number). Read it
    /// before the Kill: the stopped retries are no longer `Retrying` kin.
    ///
    /// [`SessionPool::retries_of`]: crate::session::pool::SessionPool::retries_of
    fn retries_stopped_by_kill(&self, session_id: uuid::Uuid) -> Vec<(String, u32)> {
        (self.pool.retries_of(session_id).into_iter())
            .filter_map(|id| self.pool.get_session(id))
            .map(|s| (session_label(s), s.retry_count))
            .collect()
    }

    /// #1753: name each retry a Kill stopped in the activity log.
    pub(crate) fn log_stopped_retries(&mut self, retries: Vec<(String, u32)>) {
        for (label, n) in retries {
            let text = format!("Retry {n} stopped with the killed session");
            let level = crate::tui::activity_log::LogLevel::Warn;
            self.activity_log.push_simple(label, text, level);
        }
    }

    /// The Kill dialog's last rows: the retries this Kill stops with it
    /// (#1753, [`SessionPool::retries_of`]), then the other sessions that
    /// keep running. A stopped retry is never counted as running on.
    ///
    /// [`SessionPool::retries_of`]: crate::session::pool::SessionPool::retries_of
    pub(crate) fn kill_other_rows(&self, session_id: uuid::Uuid) -> Vec<(String, String)> {
        let retries = self.pool.retries_of(session_id);
        let others = (self.pool.all_sessions().iter())
            .filter(|s| s.id != session_id && !s.status.is_terminal())
            .filter(|s| !retries.contains(&s.id))
            .count();
        let mut rows = Vec::new();
        match retries.len() {
            0 => {}
            1 => rows.push(("gone".into(), "1 retry: it stops with this session".into())),
            n => rows.push((
                "gone".into(),
                format!("{n} retries: they stop with this session"),
            )),
        }
        let other = match others {
            0 => "no other session is running".to_string(),
            1 => "1 other session keeps running".to_string(),
            n => format!("{n} other sessions keep running"),
        };
        rows.push(("other".into(), other));
        rows
    }
}
