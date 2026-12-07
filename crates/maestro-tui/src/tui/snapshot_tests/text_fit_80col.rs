//! Text that does not fit at 80 columns (#1399): it ends with `…`, wraps,
//! or drops whole parts. It is never cut mid-word, and money never prints
//! as `-0`.

use chrono::{TimeZone, Utc};
use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use super::log_drawer::{draw, log_app};
use super::make_gh_issue;
use crate::tui::activity_log::{ActivityLog, LogLevel};
use crate::tui::app::{App, TuiMode};
use crate::tui::marquee::MarqueeState;
use crate::tui::screens::IssueBrowserScreen;
use crate::tui::screens::ProjectStatsScreen;
use crate::tui::screens::milestone::{MilestoneEntry, MilestoneScreen};
use crate::tui::screens::prd::PrdScreen;
use crate::tui::screens::project_stats::{LocalStats, Section};
use crate::tui::theme::Theme;
use crate::tui::widgets::launch_dialog::{LaunchDialog, LaunchMode};
use crate::tui::widgets::stats_bar::{StatsBar, StatsBarData};

const SIZES: [(u16, u16); 2] = [(80, 24), (80, 27)];

fn rows(t: &Terminal<TestBackend>) -> Vec<String> {
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

fn row_with<'a>(rows: &'a [String], needle: &str) -> &'a str {
    rows.iter()
        .find(|r| r.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle:?}:\n{}", rows.join("\n")))
}

/// `full` is shown whole, or the row ends in `…` right after `prefix`.
fn shown_whole_or_ellipsized(row: &str, prefix: &str, full: &str) {
    if row.contains(full) {
        return;
    }
    let at = row
        .find(prefix)
        .unwrap_or_else(|| panic!("{prefix:?} missing in {row:?}"));
    assert!(
        row[at..].contains('…'),
        "{full:?} is cut without …: {row:?}"
    );
}

fn app(mode: TuiMode) -> App {
    let mut app = log_app(mode);
    app.show_activity_log = false;
    app
}

/// Dashboard › Cost (#1289).
fn cost_app() -> App {
    let mut app = app(TuiMode::Dashboard);
    app.screen_state.dashboard.view = crate::tui::screens::dashboard::usage::View::Cost;
    app
}

#[test]
fn cost_budget_label_never_prints_negative_zero() {
    for (w, h) in SIZES {
        let mut app = budget_app();
        // What `sync_state` stores with no sessions: an empty f64 sum.
        app.state.update_total_cost();
        app.total_cost = app.state.total_cost_usd;
        let out = rows(&draw(&mut app, w, h)).join("\n");
        // #1289: Dashboard › Cost's Budget panel.
        assert!(out.contains("Spent $0.00 of $50.00"), "{w}x{h}:\n{out}");
        assert!(
            !out.contains("-0"),
            "{w}x{h} prints a negative zero:\n{out}"
        );
    }
}

#[test]
fn cost_budget_label_snaps_a_negative_zero_from_any_caller() {
    let mut app = budget_app();
    app.total_cost = -0.0;
    let out = rows(&draw(&mut app, 80, 24)).join("\n");
    assert!(out.contains("Spent $0.00 of $50.00"), "{out}");
    assert!(out.contains(" 0%"), "{out}");
    assert!(!out.contains("-0"), "{out}");
}

/// Dashboard › Cost with the `[budget]` the Budget panel reads (#1289).
fn budget_app() -> App {
    let mut app = cost_app();
    let toml = "[project]\nrepo = \"owner/repo\"\n[sessions]\n\
                [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
                [github]\n[notifications]\n";
    app.config = Some(toml::from_str(toml).expect("test config parse"));
    app
}

fn prd_app() -> App {
    let mut app = app(TuiMode::Prd);
    app.prd = Some(crate::prd::model::Prd::new());
    app.screen_state.prd_screen = Some(PrdScreen::new());
    app
}

fn stats_app() -> App {
    let mut app = app(TuiMode::ProjectStats);
    let mut screen = ProjectStatsScreen::new();
    let fetched_at = Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap();
    app.now = fetched_at;
    screen.local = Section::Ready {
        value: LocalStats::default(),
        fetched_at,
    };
    screen.milestones = Section::Ready {
        value: vec![],
        fetched_at,
    };
    screen.issues = Section::Ready {
        value: Default::default(),
        fetched_at,
    };
    app.screen_state.project_stats_screen = Some(screen);
    app
}

fn milestone_app() -> App {
    let mut app = app(TuiMode::MilestoneView);
    app.screen_state.milestone_screen = Some(MilestoneScreen::new(vec![MilestoneEntry {
        number: 38,
        title: "v0.38.0 — UX Spine Follow-ups".to_string(),
        description: String::new(),
        state: "open".to_string(),
        open_issues: 2,
        closed_issues: 24,
        issues: vec![],
    }]));
    app
}

fn launch_dialog_app() -> App {
    let mut app = app(TuiMode::IssueBrowser);
    let mut screen = IssueBrowserScreen::new(vec![
        make_gh_issue(1330, "Update the launch dialog copy"),
        make_gh_issue(1329, "Run the gate twice"),
    ]);
    screen.launch_dialog = Some(LaunchDialog::new(
        vec![(1330, "Update the launch dialog copy".to_string())],
        LaunchMode::Autonomous,
    ));
    app.screen_state.issue_browser_screen = Some(screen);
    app
}

fn stats_bar_rows(w: u16) -> Vec<String> {
    let theme = Theme::dark();
    let data = StatsBarData {
        loaded: true,
        repo: "CarlosDanielDev/maestro".to_string(),
        branch: "main".to_string(),
        username: Some("CarlosDanielDev".to_string()),
        issues_open: 99,
        issues_closed: 76,
        milestone_title: None,
        milestone_closed: 0,
        milestone_total: 0,
        sessions_active: 0,
        sessions_total: 0,
        minimax_forced_count: None,
    };
    let mut t = Terminal::new(TestBackend::new(w, 3)).unwrap();
    let mut marquee = MarqueeState::new();
    t.draw(|f| {
        let area = f.area();
        StatsBar::new(data, &theme).render_with_marquee(area, f.buffer_mut(), &mut marquee);
    })
    .unwrap();
    rows(&t)
}

fn activity_log_rows(w: u16) -> Vec<String> {
    let theme = Theme::dark();
    let mut log = ActivityLog::new(10);
    log.push(crate::tui::activity_log::LogEntry {
        timestamp: Utc::now(),
        session_label: "PRD".to_string(),
        message: "PRD synced — 56 milestone(s) • ingested from #1 (github:issue-1399)".to_string(),
        level: LogLevel::Info,
        tool_meta: None,
    });
    let mut t = Terminal::new(TestBackend::new(w, 3)).unwrap();
    t.draw(|f| log.draw_in_zone(f, f.area(), &theme, false, &Utc))
        .unwrap();
    rows(&t)
}

#[test]
fn no_row_is_cut_mid_word_at_80_columns() {
    for (w, h) in SIZES {
        let ctx = format!("{w}x{h}");

        let prd = rows(&draw(&mut prd_app(), w, h));
        let hint = row_with(&prd, "[Tab] pane");
        let inner = hint.trim_matches(|c: char| c == '│' || c == ' ');
        let full = "[Tab] pane  [j/k] section  [s] save  [e] export  [y] sync  [o] explore  [R] reset  [Esc] back";
        assert!(
            full.starts_with(inner)
                && (inner.len() == full.len() || full[inner.len()..].starts_with("  ")),
            "{ctx} PRD hint row cuts a hint: {hint:?}"
        );

        let mut cost = cost_app();
        cost.pool.enqueue(super::make_session(
            crate::session::types::SessionStatus::NeedsReview,
            Some(1399),
        ));
        let cost = rows(&draw(&mut cost, w, h));
        // #1289: Spend by session's header, whole at every width.
        let header = row_with(&cost, "COST");
        assert!(header.contains("OF CAP"), "{ctx} cost header: {header:?}");

        let stats = rows(&draw(&mut stats_app(), w, h));
        let spend = row_with(&stats, "Spend");
        shown_whole_or_ellipsized(spend, "tokens", "tokens 0 in / 0 out");

        let ms = rows(&draw(&mut milestone_app(), w, h));
        // #1269: one row per milestone; done/total and START never drop.
        let counts = row_with(&ms, "24/26");
        assert!(counts.contains("0 ready"), "{ctx} START: {counts:?}");
        let title = row_with(&ms, "v0.38.0");
        shown_whole_or_ellipsized(title, "v0.38.0", "UX Spine Follow-ups");

        let bar = stats_bar_rows(w);
        shown_whole_or_ellipsized(&bar[1], "76", "closed (175)");

        let log = activity_log_rows(w);
        shown_whole_or_ellipsized(&log[1], "PRD synced", "(github:issue-1399)");
    }
}

#[test]
fn no_row_is_cut_mid_word_at_80_columns_snapshots() {
    assert_snapshot!("text_fit_prd_80x24", draw(&mut prd_app(), 80, 24).backend());
    let mut cost = cost_app();
    cost.pool.enqueue(super::make_session(
        crate::session::types::SessionStatus::NeedsReview,
        Some(1399),
    ));
    assert_snapshot!("text_fit_cost_80x24", draw(&mut cost, 80, 24).backend());
    assert_snapshot!(
        "text_fit_stats_80x24",
        draw(&mut stats_app(), 80, 24).backend()
    );
    assert_snapshot!(
        "text_fit_milestones_80x24",
        draw(&mut milestone_app(), 80, 24).backend()
    );
    assert_snapshot!(
        "text_fit_dashboard_header_80",
        stats_bar_rows(80).join("\n")
    );
}

#[test]
fn launch_dialog_options_wrap_80x24() {
    let t = draw(&mut launch_dialog_app(), 80, 24);
    let out = rows(&t).join("\n");
    // #1262: every mode states its consequence in full, and the spend,
    // the worktree and the button row fit inside the dialog.
    for mode in crate::tui::widgets::launch_dialog::LaunchMode::ALL {
        assert!(out.contains(mode.consequence()), "{mode:?} cut:\n{out}");
    }
    for text in [
        "SPEND",
        "issue-1330  branch maestro/issue-1330",
        // #1681: the row names the launch key for the focus state the
        // fixture opens with (Instructions), so `⌃S`.
        "⌃S Launch",
        "Esc cancel",
    ] {
        assert!(out.contains(text), "{text:?} missing:\n{out}");
    }
    assert_snapshot!("launch_dialog_options_wrap_80x24", t.backend());
}

/// #1280: Overview routes to the Dashboard; its empty Work list names the
/// key that starts work.
#[test]
fn overview_empty_state_names_next_action() {
    for (w, h) in SIZES {
        let mut app = app(TuiMode::Dashboard);
        let t = draw(&mut app, w, h);
        let out = rows(&t).join("\n");
        assert!(
            !out.contains("Waiting for sessions to start"),
            "{w}x{h}:\n{out}"
        );
        assert!(
            out.contains("Nothing running · start work from 1 Home"),
            "{w}x{h} names no key that starts work:\n{out}"
        );
    }
}

/// #1262: `ui::draw` feeds the dialog the live `[budget]` and spend, so the
/// real screen states the cap (not the "no budget" default) and locks Enter
/// on a projected Block.
#[test]
fn launch_dialog_states_live_budget_through_ui_draw() {
    let mut app = launch_dialog_app();
    let toml = "[project]\nrepo = \"owner/repo\"\n[sessions]\n\
                [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
                [github]\n[notifications]\n";
    app.config = Some(toml::from_str(toml).expect("test config parse"));
    app.total_cost = 12.0;
    let out = rows(&draw(&mut app, 80, 24)).join("\n");
    assert!(out.contains("$12.00 of $50.00 spent"), "{out}");
    app.total_cost = 49.8;
    let out = rows(&draw(&mut app, 80, 24)).join("\n");
    assert!(
        out.contains("⊘ locked: over the cap ($50.30 of $50.00)"),
        "{out}"
    );
    for text in ["b raises [budget] total_usd", "Esc cancel"] {
        assert!(out.contains(text), "{text:?} cut:\n{out}");
    }
}

/// #1262 judge: the selected list row starts with a Nerd Font cursor glyph
/// (U+F054) that many fonts draw two cells wide. The dialog keeps one blank
/// column between it and its left border, so the border is never covered.
#[test]
fn launch_dialog_left_border_is_whole_at_80x24() {
    let t = draw(&mut launch_dialog_app(), 80, 24);
    let buf = t.backend().buffer();
    let (top, x) = (0..buf.area.height)
        .find_map(|y| {
            (0..buf.area.width)
                .find(|&x| buf[(x, y)].symbol() == "╭")
                .map(|x| (y, x))
        })
        .expect("dialog drawn");
    let bottom = (top..buf.area.height)
        .find(|&y| buf[(x, y)].symbol() == "╰")
        .expect("dialog bottom");
    for y in top + 1..bottom {
        assert_eq!(buf[(x, y)].symbol(), "│", "row {y}: left border cell");
        // A Nerd Font icon (Private Use Area) may render two cells wide.
        let next = buf[(x - 1, y)].symbol();
        let icon = next
            .chars()
            .any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c) || c >= '\u{f0000}');
        assert!(!icon, "row {y}: icon {next:?} touches the border");
    }
}

/// #1262 judge: SPEND names the model the launch really uses: the selected
/// agent's `model`, then the default (`App::resolve_model_and_mode`).
#[test]
fn launch_dialog_names_the_selected_agents_model() {
    let mut app = launch_dialog_app();
    let toml = "[project]\nrepo = \"owner/repo\"\n[sessions]\n\
                [budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
                [github]\n[notifications]\n[agents]\ndefault = \"claude\"\n\
                [agents.claude]\nkind = \"claude\"\nenabled = true\ncommand = \"claude\"\n\
                [agents.qwen]\nkind = \"qwen\"\nenabled = true\ncommand = \"qwen\"\nmodel = \"qwen-2.5\"\n";
    app.config = Some(toml::from_str(toml).expect("test config parse"));
    app.selected_agent_id = "qwen".to_string();
    let out = rows(&draw(&mut app, 80, 24)).join("\n");
    assert!(out.contains("qwen-2.5  ·  est ≥ $0.50"), "{out}");
}
