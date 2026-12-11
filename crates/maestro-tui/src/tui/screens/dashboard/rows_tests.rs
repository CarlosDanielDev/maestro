use super::*;
use crate::provider::github::types::awaiting_pending_pr;

fn session(status: SessionStatus, issue: u64) -> Session {
    let mut s = Session::new(
        "task".into(),
        "claude-opus-4-5".into(),
        "orchestrator".into(),
        Some(issue),
        None,
    );
    s.status = status;
    s
}

fn group_of(list: &WorkList, key: WorkKey) -> Option<Group> {
    [Group::Sessions, Group::PrPipeline, Group::Finished]
        .into_iter()
        .find(|g| list.group_rows(*g).contains(&key))
}

/// #1280: one table, every status, each in the group the design names.
#[test]
fn work_list_groups() {
    use SessionStatus::*;
    let cases = [
        (Queued, Group::Sessions),
        (Spawning, Group::Sessions),
        (Running, Group::Sessions),
        (GatesRunning, Group::Sessions),
        (NeedsReview, Group::Sessions),
        // Terminal but actionable (re-run gates): stays in Sessions.
        (FailedGates, Group::Sessions),
        (Errored, Group::Sessions),
        (Paused, Group::Sessions),
        (Stalled, Group::Sessions),
        (Retrying, Group::Sessions),
        (CiFix, Group::Sessions),
        (NeedsPr, Group::Sessions),
        (ConflictFix, Group::Sessions),
        (Interactive, Group::Sessions),
        (Completed, Group::Finished),
        (Killed, Group::Finished),
    ];
    let sessions: Vec<Session> = cases
        .iter()
        .enumerate()
        .map(|(i, (st, _))| session(*st, 100 + i as u64))
        .collect();
    let refs: Vec<&Session> = sessions.iter().collect();
    let pending = [awaiting_pending_pr(545), awaiting_pending_pr(42)];
    let mut list = WorkList::default();
    list.rebuild(&refs, &[540, 538], &pending);

    for (s, (status, want)) in sessions.iter().zip(cases) {
        assert_eq!(
            group_of(&list, WorkKey::Session(s.id)),
            Some(want),
            "{status:?}"
        );
    }
    assert_eq!(
        list.group_rows(Group::PrPipeline),
        &[
            WorkKey::OpenPr(538),
            WorkKey::OpenPr(540),
            WorkKey::PendingPr(545),
            WorkKey::PendingPr(42),
        ],
        "open PRs by number, then the restored pending PRs in queue order"
    );
    assert_eq!(list.rows[0], WorkKey::Header(Group::Sessions));
    assert_eq!(
        list.selected,
        Some(WorkKey::Session(sessions[0].id)),
        "the first row that is not a header"
    );
}

#[test]
fn work_list_empty_keeps_three_headers_and_no_selection() {
    let mut list = WorkList::default();
    list.rebuild(&[], &[], &[]);
    assert_eq!(
        list.rows,
        vec![
            WorkKey::Header(Group::Sessions),
            WorkKey::Header(Group::PrPipeline),
            WorkKey::Header(Group::Finished),
        ]
    );
    assert_eq!(list.selected, None);
}

#[test]
fn selection_is_a_key_and_survives_reordering() {
    let a = session(SessionStatus::Running, 1);
    let b = session(SessionStatus::Running, 2);
    let mut list = WorkList::default();
    list.rebuild(&[&a, &b], &[], &[]);
    list.move_down();
    assert_eq!(list.selected_session(), Some(b.id));
    // `a` finishes: it moves to Finished, `b` stays selected.
    let mut a_done = a.clone();
    a_done.status = SessionStatus::Completed;
    list.rebuild(&[&a_done, &b], &[], &[]);
    assert_eq!(list.selected_session(), Some(b.id));
    // `b` is gone: the selection falls back to the first row.
    list.rebuild(&[&a_done], &[], &[]);
    assert_eq!(list.selected_session(), Some(a.id));
}

#[test]
fn moves_skip_headers_and_stop_at_the_ends() {
    let a = session(SessionStatus::Running, 1);
    let done = session(SessionStatus::Completed, 2);
    let pending = [awaiting_pending_pr(545)];
    let mut list = WorkList::default();
    list.rebuild(&[&a, &done], &[], &pending);
    list.move_up();
    assert_eq!(list.selected, Some(WorkKey::Session(a.id)));
    list.move_down();
    assert_eq!(list.selected, Some(WorkKey::PendingPr(545)));
    list.move_down();
    assert_eq!(list.selected, Some(WorkKey::Session(done.id)));
    list.move_down();
    assert_eq!(list.selected, Some(WorkKey::Session(done.id)));
}

#[test]
fn pipeline_stage_marks_the_failed_step() {
    let at = |status| {
        let p = pipeline_stage(&session(status, 1));
        (p.current, p.failed)
    };
    assert_eq!(at(SessionStatus::Running), (0, None));
    assert_eq!(at(SessionStatus::FailedGates), (1, Some(1)));
    assert_eq!(at(SessionStatus::CiFix), (4, Some(4)));
    assert_eq!(at(SessionStatus::Completed), (5, None));
}

/// #1757: a step before the current one is done only when the session data
/// says it ran and passed; the status alone is not evidence.
#[test]
fn pipeline_stage_needs_step_evidence() {
    use crate::session::transition::TransitionReason;
    use crate::session::types::{CiFixContext, GateResultEntry};
    let skipped = |s: &Session| pipeline_stage(s).skipped;

    let mut s = session(SessionStatus::Completed, 1);
    s.issue_number = None;
    assert_eq!(
        skipped(&s),
        [1, 2, 3, 4],
        "completed prompt session: only run"
    );

    s.gate_results = vec![GateResultEntry::pass("fmt", "ok")];
    assert_eq!(skipped(&s), [2, 3, 4], "gates passed");
    s.gate_results
        .push(GateResultEntry::fail("test", "1 failing"));
    assert_eq!(
        skipped(&s),
        [1, 2, 3, 4],
        "a failed gate is not passed gates"
    );
    s.gate_results.pop();

    // Judge #1828: an optional gate may fail while the required ones pass;
    // the pipeline then moves on (`GatesPassed`), so gates is done.
    let mut advisory = session(SessionStatus::Running, 5);
    advisory.gate_results = vec![
        GateResultEntry::pass("fmt", "ok"),
        GateResultEntry::fail("lint", "advisory"),
    ];
    let to = |s: &mut Session, status, reason| s.transition_to(status, reason).unwrap();
    to(
        &mut advisory,
        SessionStatus::GatesRunning,
        TransitionReason::GatesStarted,
    );
    to(
        &mut advisory,
        SessionStatus::Completed,
        TransitionReason::GatesPassed,
    );
    assert_eq!(skipped(&advisory), [2, 3, 4], "required gates passed");

    s.pushed = true;
    assert_eq!(skipped(&s), [3, 4], "pushed with no PR (auto_pr = false)");
    s.pr_number = Some(540);
    assert_eq!(skipped(&s), [4], "PR opened: pushed and PR done");
    s.ci_passed = true;
    assert!(skipped(&s).is_empty(), "CI passed: every step done");

    let mut needs_pr = session(SessionStatus::NeedsPr, 2);
    needs_pr.gate_results = vec![GateResultEntry::pass("fmt", "ok")];
    assert_eq!(skipped(&needs_pr), [2], "no push recorded and no PR");
    needs_pr.pushed = true;
    assert!(skipped(&needs_pr).is_empty(), "pushed, PR create failed");

    let mut fix = session(SessionStatus::CiFix, 3);
    fix.ci_fix_context = Some(CiFixContext {
        pr_number: 540,
        issue_number: 3,
        branch: "b".into(),
        attempt: 1,
    });
    assert_eq!(skipped(&fix), [1], "a CI fix works on a pushed PR");

    for status in [SessionStatus::Running, SessionStatus::Errored] {
        assert!(skipped(&session(status, 4)).is_empty());
    }
}
