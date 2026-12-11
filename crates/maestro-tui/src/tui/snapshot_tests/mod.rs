mod activity_log_dispatch;
mod adapt;
mod agent_graph_keybinding_hint;
mod budget_banner;
mod budget_prespawn;
mod call_log;
mod caveman_row;
mod confirm_exit;
mod confirm_exit_live_work;
mod copy_keybinding_hint;
mod cost_dashboard;
mod cut_text_80;
mod dashboard;
mod dashboard_cockpit;
mod dep_graph;
mod detail;
mod files_lens;
mod fullscreen;
mod gh_auth_expired;
mod guards;
mod home_insight;
mod home_mission;
mod home_small_terminal;
mod init_turboquant_header;
mod interaction;
mod interaction_diff_review;
mod interaction_log;
mod interaction_terminator;
mod interaction_tools;
mod issue_browser;
mod issue_browser_readiness;
mod issue_wizard;
mod landing;
mod landing_full_app;
mod launch_budget_fix;
mod log_drawer;
mod log_drawer_modals;
mod milestone;
mod milestone_review;
mod milestone_run_plan;
mod milestone_wizard;
pub(crate) mod no_color;
mod overview;
mod palette;
mod prd_screen;
mod project_stats;
mod prompt_input;
mod quota_badges;
mod retired_globals;
mod roadmap;
mod run_summary;
mod schema_tab;
mod schema_tab_modals;
mod settings_advanced_parity;
mod settings_budget_parity;
mod settings_gates_parity;
mod settings_github_parity;
mod settings_layout_parity;
mod settings_notifications_parity;
mod settings_project_parity;
mod settings_review_parity;
mod settings_schema_rows;
mod settings_sessions_parity;
mod settings_teams_parity;
mod settings_teams_warnings_parity;
mod settings_theme_parity;
mod settings_turboquant_parity;
mod shell_bars;
mod size_guard;
mod startup_orphans;
mod status_bar;
mod status_chips;
mod team_wizard;
mod text_fit_80col;
mod theme_presets;
mod toasts;
mod token_dashboard_provider_rollup;
mod turboquant_dashboard;
mod typed_confirm;
mod unpriced_totals;
mod usage;
mod usage_budget_box;
mod usage_keys;
mod usage_money;

use chrono::{TimeZone, Utc};
use ratatui::{Terminal, backend::TestBackend};
use uuid::Uuid;

use crate::session::types::{ActivityEntry, GateResultEntry, Session, SessionStatus};

pub const TERM_WIDTH: u16 = 120;
pub const TERM_HEIGHT: u16 = 40;

pub fn test_terminal() -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).unwrap()
}

pub fn fixed_start() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap()
}

/// 2m30s after fixed_start.
pub fn fixed_end() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2024, 1, 1, 10, 2, 30).unwrap()
}

/// #1515: move the queued fixture sessions into the pool's free slots, as a
/// live fleet is: the status bar counts only active sessions as running.
/// Promotion logs a timestamped `Worktree ...` line; each promoted session
/// gets its fixture activity back, so snapshots stay fixed. Keyed by issue
/// number, because `make_session` gives every session the nil id.
pub(crate) fn promote(app: &mut crate::tui::app::App) {
    let logs: Vec<(u64, Vec<ActivityEntry>)> = (app.pool.all_sessions().into_iter())
        .filter_map(|s| Some((s.issue_number?, s.activity_log.clone())))
        .collect();
    let _ = app.pool.try_promote();
    for (issue, log) in logs {
        if let Some(managed) = app.pool.find_by_issue_mut(issue) {
            managed.session.activity_log = log;
        }
    }
}

/// Both started_at and finished_at are pinned to avoid drift from
/// `elapsed_display()` calling `Utc::now()` on non-terminal sessions.
pub fn make_session(status: SessionStatus, issue_number: Option<u64>) -> Session {
    let mut s = Session::new(
        "Implement feature X".to_string(),
        "claude-opus-4-5".to_string(),
        "orchestrator".to_string(),
        issue_number,
        None,
    );
    s.id = Uuid::nil();
    s.status = status;
    s.started_at = Some(fixed_start());
    s.finished_at = Some(fixed_end());
    s.cost_usd = 0.12;
    s.context_pct = 0.35;
    s.current_activity = "Writing tests".to_string();
    s.last_message = "Analyzing codebase...".to_string();
    s.issue_title = issue_number.map(|_| "Add login flow".to_string());
    s
}

/// Build a Session with an explicit `agent_id`, `cost_usd`, and `context_pct`
/// for the provider-rollup snapshot tests (#849). Pins `started_at` /
/// `finished_at` like `make_session` so elapsed-time rendering is stable.
pub fn make_session_with_agent(
    status: SessionStatus,
    issue_number: Option<u64>,
    agent_id: &str,
    cost_usd: f64,
    context_pct: f64,
) -> Session {
    let mut s = make_session(status, issue_number);
    s.agent_id = Some(agent_id.to_string());
    s.cost_usd = cost_usd;
    s.context_pct = context_pct;
    s
}

/// Build a Session in `FailedGates` state with two pinned gate failures
/// and a retained worktree path. Used by the completion-overlay
/// snapshot tests (issue #560).
pub fn make_failed_gates_session() -> Session {
    let mut s = Session::new(
        "Implement feature X".to_string(),
        "claude-opus-4-5".to_string(),
        "orchestrator".to_string(),
        Some(560),
        None,
    );
    s.id = Uuid::from_u128(0xdead_beef);
    s.status = SessionStatus::FailedGates;
    s.started_at = Some(fixed_start());
    s.finished_at = Some(fixed_end());
    s.cost_usd = 0.42;
    s.context_pct = 0.50;
    s.issue_title = Some("Failed gates recovery test".to_string());
    s.gate_results = vec![
        GateResultEntry::fail(
            "clippy",
            "function 'role_for_subagent_dispatch' is never used (truncated)",
        ),
        GateResultEntry::fail("label_update", "'maestro:in-progress' not found"),
    ];
    s.worktree_path = Some(std::path::PathBuf::from(".maestro/worktrees/issue-560"));
    s
}

pub fn make_activity(offset_secs: i64, message: &str) -> ActivityEntry {
    ActivityEntry {
        timestamp: fixed_start() + chrono::Duration::seconds(offset_secs),
        message: message.to_string(),
    }
}

pub fn make_gh_issue(number: u64, title: &str) -> crate::provider::types::Issue {
    crate::provider::types::Issue {
        number,
        title: title.to_string(),
        body: String::new(),
        labels: vec!["maestro:ready".to_string()],
        state: "open".to_string(),
        html_url: format!("https://github.com/owner/repo/issues/{}", number),
        milestone: None,
        assignees: vec![],
    }
}
