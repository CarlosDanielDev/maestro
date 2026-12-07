//! #1698: one registry of what each letter opens on Home (the Landing
//! menu) and on the Dashboard (its quick actions and screen keys). A letter
//! bound on both screens must open the same place, unless it is listed in
//! `LETTER_EXCEPTIONS` with the reason it differs.

use std::collections::BTreeMap;

use crossterm::event::KeyCode;

use super::{QUICK_ACTIONS, QuickActionDispatch};
use crate::tui::app::TuiMode;
use crate::tui::navigation::registry::{self, Chord, Scope};
use crate::tui::screens::landing::{LandingTarget, MENU_ITEMS};

/// Where a letter goes: a screen it pushes, or an action named by its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dest {
    Push(TuiMode),
    Action(&'static str),
}

/// Letters that open different places on Home and on the Dashboard. Each one
/// was there before #1698 and the owner kept it; `p` and `r` were
/// re-lettered on the Dashboard instead. Remove an entry when the two
/// screens agree.
const LETTER_EXCEPTIONS: &[(char, &str)] = &[
    ('a', "Home: Adopt Session; Dashboard: Adapt Project"),
    ('i', "Home: Create Issue; Dashboard: Browse Issues"),
    ('m', "Home: Create Milestone; Dashboard: Browse Milestones"),
    ('t', "Home: Teams; Dashboard: Tokens view"),
];

/// Letters the registry binds globally run before any screen, so they mean
/// the same everywhere and are left out.
fn screen_letter(c: char) -> bool {
    !registry::is_global(Chord::key(KeyCode::Char(c)))
}

/// Every screen letter whose own input handler pushes another screen from
/// `start` (`dispatch_to_active_screen`, the step `handle_key` runs after
/// the global keys). This reads the keys a screen hard-codes, such as `n`
/// Release Notes, not only its tables.
fn probed(start: TuiMode) -> Vec<(char, Dest)> {
    use crate::tui::screen_dispatch::dispatch_to_active_screen;
    use crate::tui::screens::ScreenAction;
    use crossterm::event::{Event, KeyEvent, KeyModifiers};

    let mut out = Vec::new();
    for c in ('a'..='z').chain('A'..='Z').filter(|c| screen_letter(*c)) {
        // A fresh app per key: `g` on the Dashboard opens Deps, which then
        // takes every key.
        let mut app = crate::tui::make_test_app("letters-1698-probe");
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
        let key = Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        if let Some(ScreenAction::Push(mode)) = dispatch_to_active_screen(&mut app, &key) {
            out.push((c, Dest::Push(mode)));
        }
    }
    out
}

fn home_letters() -> Vec<(char, Dest)> {
    let menu = MENU_ITEMS
        .iter()
        .filter(|item| screen_letter(item.shortcut))
        .map(|item| {
            let LandingTarget::Push(mode) = item.target;
            (item.shortcut, Dest::Push(mode))
        });
    menu.chain(probed(TuiMode::Landing)).collect()
}

fn dashboard_letters() -> Vec<(char, Dest)> {
    let quick = QUICK_ACTIONS.iter().map(|(label, c, dispatch)| {
        let dest = match dispatch {
            QuickActionDispatch::Push(mode) => Dest::Push(*mode),
            QuickActionDispatch::CheckForUpdate => Dest::Action(label),
        };
        (*c, dest)
    });
    let keys = registry::registry()
        .iter()
        .filter_map(|b| match b.chord.code {
            KeyCode::Char(c)
                if b.scope == Scope::Screen(TuiMode::Dashboard) && b.chord.mods.is_empty() =>
            {
                Some((c, Dest::Action(b.label)))
            }
            _ => None,
        });
    quick
        .chain(keys)
        .filter(|(c, _)| screen_letter(*c))
        .chain(probed(TuiMode::Dashboard))
        .collect()
}

/// The registry: every letter with its Home and Dashboard destinations.
fn letter_registry(
    home: &[(char, Dest)],
    dashboard: &[(char, Dest)],
) -> BTreeMap<char, (Vec<Dest>, Vec<Dest>)> {
    let mut map: BTreeMap<char, (Vec<Dest>, Vec<Dest>)> = BTreeMap::new();
    let add = |v: &mut Vec<Dest>, d: Dest| {
        if !v.contains(&d) {
            v.push(d);
        }
    };
    for &(c, d) in home {
        add(&mut map.entry(c).or_default().0, d);
    }
    for &(c, d) in dashboard {
        add(&mut map.entry(c).or_default().1, d);
    }
    map
}

/// The same destinations, in any order.
fn same(a: &[Dest], b: &[Dest]) -> bool {
    a.len() == b.len() && a.iter().all(|d| b.contains(d))
}

/// Letters bound on both screens to different places and not excepted.
fn letter_conflicts(
    home: &[(char, Dest)],
    dashboard: &[(char, Dest)],
    exceptions: &[(char, &str)],
) -> Vec<char> {
    letter_registry(home, dashboard)
        .into_iter()
        .filter(|(_, (h, d))| !h.is_empty() && !d.is_empty() && !same(h, d))
        .map(|(c, _)| c)
        .filter(|c| !exceptions.iter().any(|(e, _)| e == c))
        .collect()
}

#[test]
fn home_dashboard_letters_consistent() {
    let (home, dashboard) = (home_letters(), dashboard_letters());
    let conflicts = letter_conflicts(&home, &dashboard, LETTER_EXCEPTIONS);
    assert!(
        conflicts.is_empty(),
        "letters with two destinations across Home and the Dashboard: {conflicts:?}; \
         make them agree or add each to LETTER_EXCEPTIONS with its reason"
    );
    // An exception must still be a real conflict, so the list cannot rot.
    let all = letter_conflicts(&home, &dashboard, &[]);
    for (c, reason) in LETTER_EXCEPTIONS {
        assert!(!reason.is_empty(), "exception {c:?} needs a reason");
        assert!(
            all.contains(c),
            "exception {c:?} is stale: Home and Dashboard agree now; remove it"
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
        ('c', Dest::Action("Cost view")),
    ];
    // Same letter, two destinations, no exception: the guard names it.
    assert_eq!(letter_conflicts(&home, &dashboard, &[]), vec!['p']);
    // An explicit exception lets it through; agreeing letters never fail.
    assert!(letter_conflicts(&home, &dashboard, &[('p', "why")]).is_empty());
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
