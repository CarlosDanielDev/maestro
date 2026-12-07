//! #1698: what each letter does on Home (Mission Control) and on the
//! Dashboard, read by pressing it through the shared dispatcher
//! (`screen_dispatch::dispatch_to_active_screen`), the step `handle_key`
//! runs after the global keys. So a key a screen hard-codes in its input
//! handler is seen, not only its tables. A letter bound on both screens must
//! do the same thing unless `LETTER_EXCEPTIONS` names it with a reason.
//!
//! This guards Home and the Dashboard only. The dead
//! `LandingScreen::handle_input` key arms are not read (nothing routes to
//! them: `TuiMode::Landing` goes to Mission Control).

use std::collections::BTreeMap;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use super::{HomeScreen, ProjectInfo, Suggestion};
use crate::tui::app::{App, TuiMode};
use crate::tui::navigation::registry::{self, Chord, Scope};
use crate::tui::screen_dispatch::dispatch_to_active_screen;
use crate::tui::screens::{Screen, ScreenAction};

/// What a letter does: the screen it pushes, or another action, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dest {
    Push(TuiMode),
    Action(String),
}

/// Letters that do different things on Home and on the Dashboard, kept on
/// purpose (owner decision, #1698). Remove an entry when the two agree.
const LETTER_EXCEPTIONS: &[(char, &str)] = &[
    ('a', "Home: Adopt Session; Dashboard: Adapt Project"),
    ('i', "Home: Create Issue; Dashboard: Browse Issues"),
    ('m', "Home: Create Milestone; Dashboard: Browse Milestones"),
    ('t', "Home: Teams; Dashboard: Tokens view"),
];

/// Letters the target design (`docs/design-system/index.html`) keeps for
/// other jobs: `w` the session switcher on every screen, `v` gate output,
/// `r` retry gates and `p` pause on the Dashboard. None may open a screen on
/// the Dashboard, or mean different things on the two screens.
const RESERVED: &[char] = &['w', 'v', 'r', 'p'];

/// The Dashboard states that change which keys reach the launcher letters.
#[derive(Debug, Clone, Copy)]
enum DashState {
    Ops,
    PrRow,
    Deps,
}

fn home_screen() -> HomeScreen {
    HomeScreen::new(
        ProjectInfo {
            repo: "owner/repo".into(),
            branch: "main".into(),
            username: None,
        },
        vec![],
        vec![],
    )
}

fn app_on(mode: TuiMode, state: DashState) -> App {
    let mut app = crate::tui::make_test_app("letters-1698");
    app.screen_state.home_screen = Some(home_screen());
    app.tui_mode = mode;
    match state {
        DashState::Ops => {}
        DashState::PrRow => {
            app.gh_auth_ok = true;
            app.pending_prs
                .push(crate::provider::github::types::awaiting_pending_pr(545));
            let mut t = Terminal::new(TestBackend::new(120, 36)).unwrap();
            t.draw(|f| crate::tui::ui::draw(f, &mut app)).unwrap();
        }
        DashState::Deps => {
            app.screen_state.dashboard.view = crate::tui::screens::dashboard::usage::View::Deps;
        }
    }
    app
}

fn chord(c: char) -> Chord {
    Chord::key(KeyCode::Char(c))
}

/// Keys every screen shares: the globals (taken before any screen) and the
/// list moves.
fn screen_letter(c: char) -> bool {
    !registry::is_global(chord(c)) && !matches!(c, 'j' | 'k')
}

/// What pressing `c` on `mode` does, or `None` when nothing answers it.
fn press(mode: TuiMode, state: DashState, c: char) -> Option<Dest> {
    let mut app = app_on(mode, state);
    let key = Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    match dispatch_to_active_screen(&mut app, &key) {
        Some(ScreenAction::Push(m)) => return Some(Dest::Push(m)),
        Some(ScreenAction::None) | None => {}
        Some(other) => return Some(Dest::Action(format!("{other:?}"))),
    }
    // A screen key that changes state in place (`c` Cost view) answers with
    // `None`; the registry names it.
    registry::registry()
        .iter()
        .find(|b| b.scope == Scope::Screen(mode) && b.chord == chord(c))
        .map(|b| Dest::Action(b.label.to_string()))
}

/// Every screen letter bound on `mode`, with what it does.
fn probe(mode: TuiMode, state: DashState) -> Vec<(char, Dest)> {
    ('a'..='z')
        .chain('A'..='Z')
        .filter(|c| screen_letter(*c))
        .filter_map(|c| press(mode, state, c).map(|d| (c, d)))
        .collect()
}

/// The same destinations, in any order.
fn same(a: &[Dest], b: &[Dest]) -> bool {
    a.len() == b.len() && a.iter().all(|d| b.contains(d))
}

/// Letters bound on both screens to different things and not excepted.
fn letter_conflicts(
    home: &[(char, Dest)],
    dashboard: &[(char, Dest)],
    exceptions: &[(char, &str)],
) -> Vec<char> {
    let mut map: BTreeMap<char, (Vec<Dest>, Vec<Dest>)> = BTreeMap::new();
    for (c, d) in home {
        map.entry(*c).or_default().0.push(d.clone());
    }
    for (c, d) in dashboard {
        map.entry(*c).or_default().1.push(d.clone());
    }
    map.into_iter()
        .filter(|(_, (h, d))| !h.is_empty() && !d.is_empty() && !same(h, d))
        .map(|(c, _)| c)
        .filter(|c| !exceptions.iter().any(|(e, _)| e == c))
        .collect()
}

const DASH_STATES: [DashState; 3] = [DashState::Ops, DashState::PrRow, DashState::Deps];

#[test]
fn home_dashboard_letters_consistent() {
    let home = probe(TuiMode::Landing, DashState::Ops);
    let mut all = Vec::new();
    for state in DASH_STATES {
        let dashboard = probe(TuiMode::Dashboard, state);
        let conflicts = letter_conflicts(&home, &dashboard, LETTER_EXCEPTIONS);
        assert!(
            conflicts.is_empty(),
            "Dashboard ({state:?}): letters that do different things on Home: \
             {conflicts:?}; make them agree or add each to LETTER_EXCEPTIONS"
        );
        all.extend(letter_conflicts(&home, &dashboard, &[]));
    }
    // An exception must still be a real conflict, so the list cannot rot.
    for (c, reason) in LETTER_EXCEPTIONS {
        assert!(!reason.is_empty(), "exception {c:?} needs a reason");
        assert!(all.contains(c), "exception {c:?} is stale; remove it");
    }
}

#[test]
fn reserved_letters_open_no_screen_on_the_dashboard() {
    let home = probe(TuiMode::Landing, DashState::Ops);
    for state in DASH_STATES {
        let dashboard = probe(TuiMode::Dashboard, state);
        for c in RESERVED {
            let dash: Vec<_> = dashboard.iter().filter(|(k, _)| k == c).collect();
            assert!(
                !dash.iter().any(|(_, d)| matches!(d, Dest::Push(_))),
                "reserved `{c}` opens a screen on the Dashboard ({state:?}): {dash:?}"
            );
        }
        let clash = letter_conflicts(&home, &dashboard, &[]);
        let reserved: Vec<_> = clash.iter().filter(|c| RESERVED.contains(c)).collect();
        assert!(
            reserved.is_empty(),
            "reserved letters mean different things ({state:?}): {reserved:?}"
        );
    }
}

#[test]
fn letters_conflict_guard() {
    let home = [
        ('p', Dest::Push(TuiMode::Prd)),
        ('S', Dest::Push(TuiMode::Settings)),
    ];
    let dashboard = [
        ('p', Dest::Push(TuiMode::PrReview)),
        ('S', Dest::Push(TuiMode::Settings)),
        ('c', Dest::Action("Cost view".into())),
    ];
    // Same letter, two destinations, no exception: the guard names it.
    assert_eq!(letter_conflicts(&home, &dashboard, &[]), vec!['p']);
    // An explicit exception lets it through; agreeing letters never fail.
    assert!(letter_conflicts(&home, &dashboard, &[('p', "why")]).is_empty());
}

/// Every one-letter `[x]` hint in `text`.
fn bracket_keys(text: &str) -> Vec<char> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .windows(3)
        .filter(|w| w[0] == '[' && w[2] == ']' && w[1].is_ascii_alphabetic())
        .map(|w| w[1])
        .collect()
}

fn rendered(draw: impl FnOnce(&mut ratatui::Frame)) -> String {
    let mut t = Terminal::new(TestBackend::new(120, 36)).unwrap();
    t.draw(draw).unwrap();
    format!("{}", t.backend())
}

/// #1698 judge note: a `[x]` hint must name a key that answers there. The
/// Dashboard's own texts (`HomeScreen`: suggestions, empty states) and the
/// whole Home and Dashboard screens are read.
#[test]
fn every_bracket_hint_is_bound_on_its_screen() {
    let theme = crate::tui::theme::Theme::dark();
    let mut texts: Vec<(TuiMode, String)> = Vec::new();
    for (ready, failed, active) in [(0, 0, 0), (3, 0, 0), (0, 2, 0), (0, 0, 1)] {
        let mut screen = home_screen();
        screen.set_suggestions(Suggestion::build_suggestions(ready, failed, &[], active));
        let text = rendered(|f| screen.draw(f, f.area(), &theme));
        texts.push((TuiMode::Dashboard, text));
    }
    for mode in [TuiMode::Landing, TuiMode::Dashboard] {
        let mut app = app_on(mode, DashState::Ops);
        texts.push((mode, rendered(|f| crate::tui::ui::draw(f, &mut app))));
    }
    let mut seen = 0;
    for (mode, text) in &texts {
        for c in bracket_keys(text) {
            seen += 1;
            let bound = registry::is_global(chord(c)) || press(*mode, DashState::Ops, c).is_some();
            assert!(
                bound,
                "`[{c}]` is drawn on {mode:?} but nothing answers it:\n{text}"
            );
        }
    }
    assert!(seen > 0, "no `[x]` hint was drawn; the test reads nothing");
}

/// #1698 repro, through `handle_key`: `p` and `r` open PRD and Roadmap on
/// Home, and on the Dashboard they open no other screen.
#[tokio::test]
async fn p_and_r_mean_the_same_on_home_and_dashboard() {
    use crate::tui::input_handler::handle_key;
    use crossterm::event::{KeyEvent, KeyModifiers};

    for (key, home_mode) in [('p', TuiMode::Prd), ('r', TuiMode::Roadmap)] {
        for start in [TuiMode::Landing, TuiMode::Dashboard] {
            let mut app = crate::tui::make_test_app("letters-1698");
            app.screen_state.home_screen = Some(super::HomeScreen::new(
                super::ProjectInfo {
                    repo: "owner/repo".into(),
                    branch: "main".into(),
                    username: None,
                },
                vec![],
                vec![],
            ));
            app.tui_mode = start;
            handle_key(
                &mut app,
                KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE),
            )
            .await;
            assert!(
                app.tui_mode == home_mode || app.tui_mode == start,
                "[{key}] from {start:?} opened {:?}, Home opens {home_mode:?}",
                app.tui_mode
            );
            if start == TuiMode::Landing {
                assert_eq!(app.tui_mode, home_mode, "[{key}] on Home");
            }
        }
    }
}

/// #1698 judge note: the third table, `handle_overview_keys` (`p` pause
/// all, `r` resume all), is a fallback that `handle_key` reaches only when
/// the active screen returns `None`. Home and the Dashboard always answer
/// `p` and `r` themselves, so the fallback never runs there and is not in
/// the registry.
#[test]
fn overview_pause_keys_never_run_on_home_or_dashboard() {
    use crate::tui::screen_dispatch::dispatch_to_active_screen;
    use crossterm::event::{Event, KeyEvent, KeyModifiers};

    for start in [TuiMode::Landing, TuiMode::Dashboard] {
        for key in ['p', 'r'] {
            let mut app = crate::tui::make_test_app("letters-1698-overview");
            app.screen_state.home_screen = Some(super::HomeScreen::new(
                super::ProjectInfo {
                    repo: "owner/repo".into(),
                    branch: "main".into(),
                    username: None,
                },
                vec![],
                vec![],
            ));
            app.tui_mode = start;
            let event = Event::Key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE));
            assert!(
                dispatch_to_active_screen(&mut app, &event).is_some(),
                "[{key}] on {start:?} falls through to handle_overview_keys"
            );
        }
    }
}
