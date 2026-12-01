//! The session `⏎` on an issue resumes instead of spawning (#1268). A second
//! agent on an issue would race the first on one branch, so every live pool
//! session counts, not only the first interactive one.

use crate::session::types::{Session, SessionMode};

/// The live session that holds `issue`. An interactive session wins over a
/// one-shot one, so an open chat is reopened first.
pub(crate) fn live_session_for_issue<'a>(
    sessions: &[&'a Session],
    issue: u64,
) -> Option<&'a Session> {
    let holds = |s: &&&'a Session| {
        !s.status.is_terminal()
            && (s.issue_number == Some(issue) || s.issue_numbers.contains(&issue))
    };
    sessions
        .iter()
        .filter(holds)
        .find(|s| s.session_mode == SessionMode::Interactive)
        .or_else(|| sessions.iter().find(holds))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::live_session_for_issue;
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
    fn resume_checks_every_pool_session() {
        let finished = session(Some(10), SessionMode::OneShot, SessionStatus::Completed);
        let one_shot = session(Some(10), SessionMode::OneShot, SessionStatus::Running);
        let other = session(Some(11), SessionMode::Interactive, SessionStatus::Running);
        let all = [&finished, &one_shot, &other];

        // A live one-shot session on the issue is found, though it is not
        // interactive and is not the first session in the pool.
        let found = live_session_for_issue(&all, 10).expect("live session on issue 10");
        assert!(std::ptr::eq(found, &one_shot));

        // A terminal session alone does not block a fresh launch.
        assert!(live_session_for_issue(&[&finished], 10).is_none());

        // Interactive wins when both kinds are live on the same issue.
        let chat = session(Some(10), SessionMode::Interactive, SessionStatus::Running);
        let both = [&one_shot, &chat];
        let found = live_session_for_issue(&both, 10).expect("live session on issue 10");
        assert!(std::ptr::eq(found, &chat));

        // A unified session counts for every issue it lists.
        let mut unified = session(None, SessionMode::OneShot, SessionStatus::Running);
        unified.issue_numbers = vec![20, 21];
        assert!(std::ptr::eq(
            live_session_for_issue(&[&unified], 21).expect("unified holds 21"),
            &unified
        ));

        assert!(live_session_for_issue(&all, 99).is_none());
    }
}
