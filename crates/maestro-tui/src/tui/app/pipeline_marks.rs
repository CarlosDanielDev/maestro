//! #1757: the marks the Dashboard pipeline stepper reads from a session,
//! set on every session working on the same PR (the one that opened it
//! and its CI / conflict fix sessions share an issue number, so a lookup
//! by issue would mark only one of them).

use super::App;

impl App {
    /// Set `ci_passed` on every session whose PR in work is `pr`.
    pub(super) fn set_ci_passed(&mut self, pr: u64, passed: bool) {
        let ids: Vec<uuid::Uuid> = (self.pool.all_sessions().into_iter())
            .filter(|s| s.pr_in_work() == Some(pr))
            .map(|s| s.id)
            .collect();
        for id in ids {
            if let Some(s) = self.pool.get_session_mut(id) {
                s.ci_passed = passed;
            }
        }
    }
}
