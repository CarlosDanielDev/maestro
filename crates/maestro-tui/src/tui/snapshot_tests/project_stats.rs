//! Project stats with one section failed (#1273): the other sections still
//! draw their data, and the failed one says why without showing a fake 0.

use chrono::{TimeZone, Utc};

use super::log_drawer::{draw, log_app};
use crate::tui::app::TuiMode;
use crate::tui::screens::ProjectStatsScreen;
use crate::tui::screens::project_stats::{
    LocalStats, MilestoneProgress, RecentActivityRow, Section, SessionMetrics,
};

#[test]
fn stats_partial_failure() {
    let now = Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap();
    let mut app = log_app(TuiMode::ProjectStats);
    app.show_activity_log = false;
    app.now = now;

    let mut screen = ProjectStatsScreen::new();
    screen.local = Section::Ready {
        value: LocalStats {
            sessions: SessionMetrics {
                total_sessions: 4,
                completed_sessions: 3,
                total_cost_usd: 1.23,
                total_input_tokens: 100,
                total_output_tokens: 200,
            },
            recent_activity: vec![RecentActivityRow {
                issue_number: Some(290),
                label: "Landing page".into(),
                status: "completed".into(),
                cost_usd: 0.5,
                elapsed: "1m".into(),
            }],
        },
        fetched_at: now,
    };
    screen.milestones = Section::Ready {
        value: vec![MilestoneProgress {
            title: "v0.33.0 Input standardization".into(),
            closed: 2,
            total: 10,
            due_on: Some(Utc.with_ymd_and_hms(2099, 12, 31, 0, 0, 0).unwrap()),
            created_at: Some(Utc.with_ymd_and_hms(2026, 11, 1, 0, 0, 0).unwrap()),
        }],
        fetched_at: now,
    };
    screen.issues = Section::Failed {
        reason: "gh auth login required".into(),
    };
    app.screen_state.project_stats_screen = Some(screen);

    let t = draw(&mut app, 100, 30);
    insta::assert_snapshot!(t.backend());
}
