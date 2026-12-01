//! The issues browser's view of the session pool (#1268): which issues a
//! session holds, which of them are running, and what `⏎` does with them.
//! One predicate (`holds_issue`) feeds the row state and the `⏎` lookup, so
//! the two cannot disagree.

use crate::session::types::{Session, SessionMode, SessionStatus};
use std::collections::HashSet;

/// Does this session hold `issue`? A unified session holds every issue it
/// lists, not only its first.
pub(crate) fn holds_issue(session: &Session, issue: u64) -> bool {
    session.issue_number == Some(issue) || session.issue_numbers.contains(&issue)
}

/// Issues that a session is actively running on: the session is past the
/// queue and not terminal. A queued session holds its issue but is not
/// running, so the row does not show `●` for it.
pub(crate) fn running_issues(sessions: &[&Session]) -> HashSet<u64> {
    sessions
        .iter()
        .filter(|s| !s.status.is_terminal() && !matches!(s.status, SessionStatus::Queued))
        .flat_map(|s| {
            s.issue_number
                .into_iter()
                .chain(s.issue_numbers.iter().copied())
        })
        .collect()
}

/// The live session that holds `issue`, queued ones included, so a second
/// agent never starts on the same issue. An interactive session wins over a
/// one-shot one, so an open chat is reopened first.
pub(crate) fn live_session_for_issue<'a>(
    sessions: &[&'a Session],
    issue: u64,
) -> Option<&'a Session> {
    let live_holder = |s: &&&'a Session| !s.status.is_terminal() && holds_issue(s, issue);
    sessions
        .iter()
        .filter(live_holder)
        .find(|s| s.session_mode == SessionMode::Interactive)
        .or_else(|| sessions.iter().find(live_holder))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::{live_session_for_issue, running_issues};
    use crate::session::types::{Session, SessionMode, SessionStatus};

    fn session(issue: Option<u64>, mode: SessionMode, status: SessionStatus) -> Session {
        let mut s = Session::new(
            "prompt".to_string(),
            "opus".to_string(),
            "orchestrator".to_string(),
            issue,
            None,
        );
        s.session_mode = mode;
        s.status = status;
        s
    }

    #[test]
    fn live_session_for_issue_finds_any_holder() {
        let finished = session(Some(10), SessionMode::OneShot, SessionStatus::Completed);
        let one_shot = session(Some(10), SessionMode::OneShot, SessionStatus::Running);
        let other = session(Some(11), SessionMode::Interactive, SessionStatus::Running);
        let all = [&finished, &one_shot, &other];

        // A live one-shot session is found though it is not the first in the pool.
        let found = live_session_for_issue(&all, 10).expect("live session on issue 10");
        assert!(std::ptr::eq(found, &one_shot));

        // A terminal session alone does not block a fresh launch.
        assert!(live_session_for_issue(&[&finished], 10).is_none());

        // Interactive wins when both kinds are live on the same issue.
        let chat = session(Some(10), SessionMode::Interactive, SessionStatus::Running);
        let both = [&one_shot, &chat];
        let found = live_session_for_issue(&both, 10).expect("live session on issue 10");
        assert!(std::ptr::eq(found, &chat));

        assert!(live_session_for_issue(&all, 99).is_none());
    }

    #[test]
    fn running_and_enter_share_one_predicate() {
        // A unified session holds 20 and 21: both show running, and Enter on
        // either finds it.
        let mut unified = session(None, SessionMode::OneShot, SessionStatus::Running);
        unified.issue_numbers = vec![20, 21];
        // A queued session holds 30: Enter finds it, but the row is not running.
        let queued = session(Some(30), SessionMode::OneShot, SessionStatus::Queued);
        let all = [&unified, &queued];

        let running = running_issues(&all);
        assert_eq!(running, std::collections::HashSet::from([20, 21]));
        for issue in [20, 21] {
            assert!(running.contains(&issue));
            assert!(live_session_for_issue(&all, issue).is_some());
        }
        assert!(!running.contains(&30));
        assert!(live_session_for_issue(&all, 30).is_some());
    }
}
