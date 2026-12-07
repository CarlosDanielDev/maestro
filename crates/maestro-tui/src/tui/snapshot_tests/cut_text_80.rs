//! At 80 columns no one-line text is cut at the right edge without `…`
//! (#1688, after #1399): the Roadmap and PRD hint rows, the Settings help
//! line. The PR Review row is in `screens/pr_review/provenance_tests.rs`.

use chrono::NaiveDate;
use ratatui::{Terminal, backend::TestBackend};

use crate::config::Config;
use crate::flags::store::FeatureFlags;
use crate::tui::screens::Screen;
use crate::tui::screens::prd::PrdScreen;
use crate::tui::screens::roadmap::RoadmapScreen;
use crate::tui::screens::settings::{SettingsScreen, SettingsTab};
use crate::tui::theme::Theme;

const ROADMAP_HINTS: &str = "[j/k] move  [Enter] expand/collapse  [r] refresh  [/] filter label  [a] filter assignee  [o] open-only  [c] closed-only  [x] clear filters  [Esc] back";
const PRD_INTRO: &str = "Live document for your project. [Tab] switches pane, [j/k] moves rows, [n] adds items, [y] syncs, [s] saves, [Esc] exits.";
const HEAVY_HELP: &str = "Heavy Task Limit · default 2 · Maximum simultaneous heavy tasks";

fn text(terminal: &Terminal<TestBackend>) -> String {
    let buf = terminal.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of the row holding `needle`, from `needle` on, without the
/// right border and its padding.
fn row_from<'a>(screen: &'a str, needle: &str) -> &'a str {
    let row = screen
        .lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle:?} in:\n{screen}"));
    let start = row.find(needle).unwrap_or(0);
    row[start..].trim_end_matches('│').trim_end()
}

/// `shown` is `full`, or ends with `…`, or (with `whole_hints`) stops at a
/// two-space hint gap so no hint is cut mid-word.
fn assert_not_cut(shown: &str, full: &str, whole_hints: bool, screen: &str) {
    if shown == full || shown.ends_with('…') {
        return;
    }
    let whole = whole_hints && full.starts_with(shown) && full[shown.len()..].starts_with("  ");
    assert!(whole, "cut without …: {shown:?}\n{screen}");
}

fn roadmap_80() -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("backend must init");
    let mut screen = RoadmapScreen::new();
    let today = NaiveDate::from_ymd_opt(2026, 12, 7).expect("valid date");
    terminal
        .draw(|f| {
            crate::tui::screens::roadmap::draw(f, f.area(), &mut screen, &Theme::dark(), 0, today)
        })
        .expect("draw must succeed");
    text(&terminal)
}

fn prd_80() -> String {
    let mut app = super::log_drawer::log_app(crate::tui::app::TuiMode::Prd);
    app.prd = Some(crate::prd::model::Prd::new());
    app.screen_state.prd_screen = Some(PrdScreen::new());
    text(&super::log_drawer::draw(&mut app, 80, 24))
}

fn settings_advanced_80() -> String {
    let toml = "[project]\nrepo = \"owner/repo\"\n[sessions]\n[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n[github]\n[notifications]\n";
    let config: Config = toml::from_str(toml).expect("config must parse");
    let mut screen = SettingsScreen::new(config, FeatureFlags::default());
    screen.jump_to_tab(SettingsTab::Advanced);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("backend must init");
    terminal
        .draw(|f| screen.draw(f, f.area(), &Theme::dark()))
        .expect("draw must succeed");
    text(&terminal)
}

#[test]
fn roadmap_prd_hints_fit_80() {
    let roadmap = roadmap_80();
    assert_not_cut(
        row_from(&roadmap, "[j/k] move"),
        ROADMAP_HINTS,
        true,
        &roadmap,
    );
    let prd = prd_80();
    assert_not_cut(row_from(&prd, "Live document"), PRD_INTRO, false, &prd);
}

#[test]
fn settings_description_ellipsis() {
    let out = settings_advanced_80();
    let shown = row_from(&out, "Heavy Task Limit");
    assert!(
        shown.ends_with('…'),
        "clipped help must end with …: {shown:?}\n{out}"
    );
    assert_not_cut(shown, HEAVY_HELP, false, &out);
}

#[test]
fn no_cut_without_ellipsis_80() {
    let roadmap = roadmap_80();
    assert_not_cut(
        row_from(&roadmap, "[j/k] move"),
        ROADMAP_HINTS,
        true,
        &roadmap,
    );
    let prd = prd_80();
    assert_not_cut(row_from(&prd, "Live document"), PRD_INTRO, false, &prd);
    let settings = settings_advanced_80();
    assert_not_cut(
        row_from(&settings, "Heavy Task Limit"),
        HEAVY_HELP,
        false,
        &settings,
    );
}
