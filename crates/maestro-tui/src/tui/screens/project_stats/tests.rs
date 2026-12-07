use super::draw_helpers::failed_reason_text;
use super::risk::{MilestoneRisk, risk_of};
use super::*;
use crate::tui::screens::test_helpers::key_event;
use chrono::{DateTime, Duration, TimeZone, Utc};
use ratatui::{Terminal, backend::TestBackend};

fn make_local() -> LocalStats {
    LocalStats {
        sessions: SessionMetrics {
            total_sessions: 4,
            completed_sessions: 3,
            total_cost_usd: 1.23,
            total_input_tokens: 100,
            total_output_tokens: 200,
        },
        recent_activity: vec![RecentActivityRow {
            issue_number: Some(290),
            label: "Landing".into(),
            status: "completed".into(),
            cost_usd: 0.5,
            elapsed: "1m".into(),
        }],
    }
}

fn make_progress() -> MilestoneProgress {
    MilestoneProgress {
        title: "v0.15.0".into(),
        closed: 3,
        total: 12,
        due_on: None,
        created_at: None,
    }
}

fn make_issues() -> IssueCounts {
    IssueCounts {
        open: 5,
        closed: 10,
        ready: 2,
        failed: 1,
        done: 8,
    }
}

/// A fixed clock, so age labels do not depend on when the test runs.
pub(super) fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap()
}

fn render(screen: &mut ProjectStatsScreen, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let buf = terminal.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn new_starts_loading() {
    let s = ProjectStatsScreen::new();
    assert!(matches!(s.local, Section::Loading));
    assert!(matches!(s.milestones, Section::Loading));
    assert!(matches!(s.issues, Section::Loading));
}

#[test]
fn stats_sections_independent() {
    let mut s = ProjectStatsScreen::new();
    s.local = Section::Ready {
        value: make_local(),
        fetched_at: Utc::now(),
    };
    assert!(matches!(s.milestones, Section::Loading));
    assert!(matches!(s.issues, Section::Loading));

    s.milestones = Section::Failed {
        reason: "gh auth login".into(),
    };
    assert!(matches!(s.local, Section::Ready { .. }));
    assert!(matches!(s.issues, Section::Loading));

    let text = render(&mut s, 100, 30);
    assert!(text.contains("Landing"), "local rows still drawn:\n{text}");
    assert!(text.contains("gh auth login"), "failure drawn:\n{text}");
    assert!(
        !text.contains("Loading project stats"),
        "no full-screen spinner:\n{text}"
    );
}

#[test]
fn section_from_result_keeps_error_reason() {
    let now = Utc::now();
    let failed = Section::<IssueCounts>::from_result(Err(anyhow::anyhow!("boom")), now);
    assert!(matches!(failed, Section::Failed { ref reason } if reason.contains("boom")));

    let ready = Section::from_result(Ok(make_issues()), now);
    assert!(matches!(ready, Section::Ready { fetched_at, .. } if fetched_at == now));
}

#[test]
fn apply_local_sets_only_local_section() {
    let mut s = ProjectStatsScreen::new();
    s.apply_local(Ok(make_local()));
    assert!(matches!(s.local, Section::Ready { .. }));
    assert!(matches!(s.milestones, Section::Loading));
    assert!(matches!(s.issues, Section::Loading));
}

#[test]
fn esc_returns_pop() {
    let mut s = ProjectStatsScreen::new();
    let action = s.handle_input(&key_event(KeyCode::Esc), InputMode::Normal);
    assert_eq!(action, ScreenAction::Pop);
}

#[test]
fn j_does_not_scroll_past_end() {
    let mut s = ProjectStatsScreen::new();
    s.local = Section::Ready {
        value: LocalStats {
            recent_activity: vec![
                RecentActivityRow {
                    issue_number: None,
                    label: "a".into(),
                    status: "completed".into(),
                    cost_usd: 0.0,
                    elapsed: "1s".into(),
                },
                RecentActivityRow {
                    issue_number: None,
                    label: "b".into(),
                    status: "completed".into(),
                    cost_usd: 0.0,
                    elapsed: "1s".into(),
                },
            ],
            ..Default::default()
        },
        fetched_at: Utc::now(),
    };
    for _ in 0..10 {
        s.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
    }
    assert_eq!(s.scroll_offset, 1);
}

mod empty_state_keys;

#[test]
fn k_does_not_scroll_below_zero() {
    let mut s = ProjectStatsScreen::new();
    s.handle_input(&key_event(KeyCode::Char('k')), InputMode::Normal);
    assert_eq!(s.scroll_offset, 0);
}

#[test]
fn milestone_progress_ratio_clamps_at_one() {
    let m = MilestoneProgress {
        closed: 20,
        total: 10,
        ..make_progress()
    };
    assert_eq!(m.ratio(), 1.0);
    assert_eq!(m.percent(), 100);
}

#[test]
fn milestone_progress_zero_total_returns_zero_ratio() {
    let m = MilestoneProgress {
        closed: 0,
        total: 0,
        ..make_progress()
    };
    assert_eq!(m.ratio(), 0.0);
}

#[test]
fn milestone_percent_rounds_to_nearest() {
    let m = MilestoneProgress {
        closed: 1,
        total: 3,
        ..make_progress()
    };
    assert_eq!(m.percent(), 33);
}

#[test]
fn session_metrics_success_rate_handles_empty() {
    let m = SessionMetrics::default();
    assert_eq!(m.success_rate(), 0.0);
}

#[test]
fn session_metrics_success_rate_calculates() {
    let m = SessionMetrics {
        total_sessions: 4,
        completed_sessions: 3,
        ..Default::default()
    };
    assert!((m.success_rate() - 0.75).abs() < 1e-9);
}

type RiskCase = (u32, u32, Option<i64>, Option<i64>, MilestoneRisk);

#[test]
fn milestone_risk() {
    let now = Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap();
    // (closed, total, due in days, created how many days ago, expected)
    let cases: [RiskCase; 8] = [
        (10, 10, Some(5), Some(10), MilestoneRisk::OnTrack),
        (2, 10, None, Some(10), MilestoneRisk::NoDue),
        (7, 10, Some(-2), Some(10), MilestoneRisk::AtRisk),
        (5, 10, Some(10), Some(10), MilestoneRisk::OnTrack),
        (2, 10, Some(10), Some(10), MilestoneRisk::AtRisk),
        (0, 4, Some(30), Some(3), MilestoneRisk::AtRisk),
        (2, 10, Some(10), None, MilestoneRisk::OnTrack),
        (0, 4, Some(10), Some(0), MilestoneRisk::OnTrack),
    ];
    for (closed, total, due_in, created_ago, expected) in cases {
        let m = MilestoneProgress {
            title: "m".into(),
            closed,
            total,
            due_on: due_in.map(|d| now + Duration::days(d)),
            created_at: created_ago.map(|d| now - Duration::days(d)),
        };
        assert_eq!(
            risk_of(&m, now),
            expected,
            "closed {closed}/{total}, due {due_in:?}, created {created_ago:?}"
        );
    }
}

#[test]
fn age_label_units() {
    let now = Utc::now();
    assert_eq!(age_label(now - Duration::seconds(40), now), "just now");
    assert_eq!(age_label(now - Duration::minutes(3), now), "3m ago");
    assert_eq!(age_label(now - Duration::hours(2), now), "2h ago");
    assert_eq!(age_label(now - Duration::days(3), now), "3d ago");
}

#[test]
fn stats_cached_with_age() {
    let mut s = ProjectStatsScreen::new();
    s.set_now(fixed_now());
    s.milestones = Section::Ready {
        value: vec![make_progress()],
        fetched_at: fixed_now() - Duration::minutes(3),
    };
    s.issues = Section::Failed {
        reason: "rate limited".into(),
    };

    // Returning to the tab: cached data stays, failed parts retry.
    s.start_refresh();
    assert!(matches!(s.milestones, Section::Ready { .. }));
    assert!(matches!(s.issues, Section::Loading));

    let text = render(&mut s, 100, 30);
    assert!(text.contains("3m ago"), "cached age shown:\n{text}");
}

#[test]
fn milestone_dates_parse_from_github_strings() {
    use crate::provider::types::Milestone;
    let rows = milestone_progress(vec![Milestone {
        number: 1,
        title: "v1".into(),
        description: String::new(),
        state: "open".into(),
        open_issues: 3,
        closed_issues: 1,
        due_on: Some("2026-12-05T08:00:00Z".into()),
        created_at: Some("not a date".into()),
    }]);
    assert_eq!(
        rows[0].due_on,
        Some(Utc.with_ymd_and_hms(2026, 12, 5, 8, 0, 0).unwrap())
    );
    assert_eq!(rows[0].created_at, None);
    assert_eq!((rows[0].closed, rows[0].total), (1, 4));
}

#[test]
fn failed_reason_is_sanitized_before_drawing() {
    let mut s = ProjectStatsScreen::new();
    s.milestones = Section::Failed {
        reason: "gh \x1b[31mred\x1b[0m\nsecond line".into(),
    };

    let text = render(&mut s, 100, 30);
    assert!(!text.contains('\x1b'), "escape bytes removed:\n{text}");
    let failed_row = text
        .lines()
        .find(|l| l.contains("Failed:"))
        .unwrap_or_else(|| panic!("failed row drawn:\n{text}"));
    assert!(
        failed_row.contains("second line"),
        "newline folded into the row:\n{text}"
    );
}

#[test]
fn failed_reason_text_is_one_clean_row() {
    let out = failed_reason_text("gh \x1b[31mred\x1b[0m\nsecond line");
    assert!(!out.contains('\x1b'), "escape bytes removed: {out:?}");
    assert!(!out.contains('\n'), "newline removed: {out:?}");
    assert_eq!(out, "gh  [31mred [0m second line");
}

#[test]
fn reopen_refetches_only_parts_that_are_not_ready() {
    let mut s = ProjectStatsScreen::new();
    let cached = Utc.with_ymd_and_hms(2026, 11, 30, 11, 57, 0).unwrap();
    s.milestones = Section::Ready {
        value: vec![make_progress()],
        fetched_at: cached,
    };
    s.issues = Section::Failed {
        reason: "rate limited".into(),
    };

    let plan = s.start_refresh();
    assert_eq!(
        plan,
        FetchPlan {
            milestones: false,
            issues: true,
        }
    );
    assert!(
        matches!(s.milestones, Section::Ready { fetched_at, .. } if fetched_at == cached),
        "cached milestones kept"
    );
    assert!(matches!(s.issues, Section::Loading));
}

#[test]
fn age_labels_use_the_clock_given_to_the_screen() {
    let now = fixed_now();
    let mut s = ProjectStatsScreen::new();
    s.set_now(now);
    s.issues = Section::Ready {
        value: make_issues(),
        fetched_at: now - Duration::minutes(3),
    };

    let text = render(&mut s, 100, 30);
    assert!(
        text.contains("Issues · 3m ago"),
        "age from given clock:\n{text}"
    );
}
