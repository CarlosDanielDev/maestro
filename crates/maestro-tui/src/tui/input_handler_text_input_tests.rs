//! #1377: one check (`is_text_input_mode`) answers "is a text field
//! focused?", and every global bare-key handler uses it: the upgrade keys,
//! the `y` restart in the run loop and the digit tab switch.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use super::{
    KeyAction, handle_key, handle_key_under_size_guard, is_restart_key, is_text_input_mode,
};
use crate::tui::app::{App, TuiMode};
use crate::tui::help::HelpOverlayState;
use crate::tui::screens::prd::{EditTarget, PrdScreen};
use crate::tui::screens::roadmap::{FilterField, RoadmapScreen};
use crate::tui::screens::{
    InteractionScreen, IssueBrowserScreen, IssueWizardScreen, MilestoneWizardScreen,
    PromptInputScreen, team_wizard::test_helpers as teams,
};
use crate::updater::{ReleaseInfo, UpgradeState};

/// The smallest size that is laid out: keys reach the screens.
const AREA: Rect = Rect::new(0, 0, 80, 24);

/// One key through the run-loop order in `tui/mod.rs`: size guard, then the
/// restart key, then `handle_key`. The restart is mocked: it is not run, the
/// return value says whether the run loop would have called it (the restart
/// key, or `KeyAction::Restart` from a confirmed Confirm Restart, #1489).
async fn send(app: &mut App, code: KeyCode) -> bool {
    let key = KeyEvent::new(code, KeyModifiers::NONE);
    if let Some(action) = handle_key_under_size_guard(app, key, AREA).await {
        return matches!(action, KeyAction::Restart);
    }
    if is_restart_key(app, &key) {
        return true;
    }
    matches!(handle_key(app, key).await, KeyAction::Restart)
}

/// The download double: a non-GitHub URL fails the installer's trust check
/// before any network call or file write, so a started download is harmless.
fn available() -> UpgradeState {
    UpgradeState::Available(ReleaseInfo {
        tag: "v99.0.0".into(),
        version: "99.0.0".into(),
        download_url: "http://127.0.0.1/untrusted-1377".into(),
    })
}

fn ready_to_restart() -> UpgradeState {
    UpgradeState::ReadyToRestart {
        version: "99.0.0".into(),
        backup_path: "/nonexistent-1377".into(),
    }
}

fn base_app(mode: TuiMode) -> App {
    let mut app = crate::tui::make_test_app("text-input-keys");
    app.tui_mode = mode;
    app
}

fn on_interaction() -> App {
    let mut app = base_app(TuiMode::Interaction);
    app.screen_state.interaction_screen = Some(InteractionScreen::new());
    app
}

fn on_prompt_input() -> App {
    let mut app = base_app(TuiMode::PromptInput);
    app.screen_state.prompt_input_screen = Some(PromptInputScreen::new());
    app
}

fn on_session_switcher() -> App {
    base_app(TuiMode::SessionSwitcher)
}

fn on_issue_browser_filter() -> App {
    let mut app = base_app(TuiMode::IssueBrowser);
    app.screen_state.issue_browser_screen = Some(IssueBrowserScreen::new(vec![]));
    let m = KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE);
    let event = crossterm::event::Event::Key(m);
    let _ = crate::tui::screen_dispatch::dispatch_to_active_screen(&mut app, &event);
    assert!(is_text_input_mode(&app), "m opens the milestone filter");
    app
}

/// #1262: the shared launch dialog, instructions focused.
fn on_issue_launch_dialog() -> App {
    let mut app = base_app(TuiMode::IssueBrowser);
    let mut screen = IssueBrowserScreen::new(vec![]);
    screen.launch_dialog = Some(crate::tui::widgets::launch_dialog::LaunchDialog::new(
        vec![(1, "Add login flow".to_string())],
        crate::tui::widgets::launch_dialog::LaunchMode::Autonomous,
    ));
    app.screen_state.issue_browser_screen = Some(screen);
    app
}

/// #1269: the launch dialog over the Milestones Run queue.
fn on_run_queue_launch_dialog() -> App {
    use crate::tui::screens::run_queue::RunQueue;
    let mut app = base_app(TuiMode::QueueConfirmation);
    let plan = crate::work::run_plan::RunPlan {
        waves: vec![vec![1]],
        ..Default::default()
    };
    let titles = std::collections::HashMap::from([(1, "Add login flow".to_string())]);
    let mut run = RunQueue::new("v1".into(), 1, plan, titles);
    run.open_launch_dialog();
    app.screen_state.queue_confirmation_screen =
        Some(crate::tui::screens::QueueConfirmationScreen::from_run(run));
    app
}

fn on_issue_wizard_basic_info() -> App {
    use crate::tui::screens::issue_wizard::IssueWizardStep;
    let mut app = base_app(TuiMode::IssueWizard);
    let mut wizard = IssueWizardScreen::new();
    while wizard.step() != IssueWizardStep::BasicInfo {
        wizard.try_advance();
    }
    app.screen_state.issue_wizard_screen = Some(wizard);
    app
}

fn on_milestone_wizard() -> App {
    let mut app = base_app(TuiMode::MilestoneWizard);
    app.screen_state.milestone_wizard_screen = Some(MilestoneWizardScreen::new());
    app
}

fn on_prd_edit() -> App {
    let mut app = base_app(TuiMode::Prd);
    app.prd = Some(crate::prd::model::Prd::new());
    let mut prd = PrdScreen::new();
    prd.edit = Some(EditTarget::NewGoal {
        buffer: crate::tui::widgets::input::Input::single_line(
            crate::tui::widgets::input::InputConfig::new(),
        ),
    });
    app.screen_state.prd_screen = Some(prd);
    app
}

fn on_roadmap_filter(field: FilterField) -> App {
    let mut app = base_app(TuiMode::Roadmap);
    let mut roadmap = RoadmapScreen::new();
    roadmap.editing_filter = Some(field);
    app.screen_state.roadmap_screen = Some(roadmap);
    app
}

fn on_help_search() -> App {
    let mut app = base_app(TuiMode::Dashboard);
    let mut help = HelpOverlayState::new();
    help.search_active = true;
    app.help_state = Some(help);
    app
}

/// #1261: the kill dialog's typed issue number.
fn on_kill_confirm() -> App {
    base_app(TuiMode::ConfirmKill(uuid::Uuid::nil()))
}

/// #1261: the bypass warning's typed `CONFIRM`.
fn on_bypass_warning() -> App {
    let mut app = base_app(TuiMode::BypassWarning);
    app.screen_state.bypass_warning_screen =
        Some(crate::tui::screens::bypass_warning::BypassWarningState::new());
    app
}

/// #1287: the run loop's "Stop the run?" typed confirm.
fn on_run_loop_stop() -> App {
    let mut app = base_app(TuiMode::QueueExecution);
    let stop = crate::tui::screens::run_loop::StopDialog::new(1, false, 2, Some(5.0));
    app.screen_state.run_loop.stop = Some(stop);
    app
}

/// #1255: the ⌃K palette's query field, opened over Overview.
fn on_palette() -> App {
    let mut app = base_app(TuiMode::Dashboard);
    super::open_palette(&mut app);
    app
}

#[test]
fn text_input_mode_true_for_prd_edit_field() {
    assert!(is_text_input_mode(&on_prd_edit()));
}

#[test]
fn text_input_mode_false_for_prd_without_edit() {
    let mut app = on_prd_edit();
    app.screen_state.prd_screen.as_mut().unwrap().edit = None;
    assert!(!is_text_input_mode(&app));
}

#[test]
fn text_input_mode_true_for_roadmap_label_filter() {
    assert!(is_text_input_mode(&on_roadmap_filter(FilterField::Label)));
}

#[test]
fn text_input_mode_true_for_roadmap_assignee_filter() {
    assert!(is_text_input_mode(&on_roadmap_filter(
        FilterField::Assignee
    )));
}

#[test]
fn text_input_mode_true_for_help_overlay_search() {
    assert!(is_text_input_mode(&on_help_search()));
}

#[test]
fn text_input_mode_false_for_help_overlay_without_search() {
    let mut app = on_help_search();
    app.help_state.as_mut().unwrap().search_active = false;
    assert!(!is_text_input_mode(&app));
}

#[test]
fn stale_edit_state_on_another_screen_is_not_text_input() {
    let mut app = on_prd_edit();
    let roadmap = on_roadmap_filter(FilterField::Label);
    app.screen_state.roadmap_screen = roadmap.screen_state.roadmap_screen;
    app.tui_mode = TuiMode::Dashboard;
    assert!(!is_text_input_mode(&app));
}

#[tokio::test]
async fn ready_to_restart_y_ignored_in_text_input() {
    let mut app = on_interaction();
    app.upgrade_state = ready_to_restart();
    for c in "yes".chars() {
        assert!(!send(&mut app, KeyCode::Char(c)).await, "no restart on {c}");
    }
    let text = app
        .screen_state
        .interaction_screen
        .as_ref()
        .unwrap()
        .editor_text();
    assert_eq!(text, "yes", "the y is typed into the composer");
    assert!(matches!(
        app.upgrade_state,
        UpgradeState::ReadyToRestart { .. }
    ));
}

#[tokio::test]
async fn ready_to_restart_bare_y_outside_text_input_restarts() {
    let mut app = base_app(TuiMode::Dashboard);
    app.upgrade_state = ready_to_restart();
    assert!(send(&mut app, KeyCode::Char('y')).await);
}

/// #1489: a restart stops the agents, so `y` with live work opens Confirm
/// Restart, which names what stops; holding `y` (or two presses) restarts.
#[tokio::test]
async fn restart_key_with_live_work_opens_confirm() {
    let mut app = live_ready_to_restart();
    assert!(
        !send(&mut app, KeyCode::Char('y')).await,
        "restarted over live work"
    );
    assert_eq!(app.tui_mode, TuiMode::ConfirmExit);
    assert!(app.running);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    t.draw(|f| crate::tui::ui::draw(f, &mut app)).unwrap();
    let out = format!("{}", t.backend());
    assert!(
        !out.contains("Confirm Exit"),
        "one name for the dialog:\n{out}"
    );
    let footer = out.lines().last().unwrap_or_default();
    // #1557: the way out (⌃Q) is shown next to the `y` hold.
    for hint in ["y hold to restart", "⌃Q quit", "Esc stay"] {
        assert!(footer.contains(hint), "{hint}: {footer}");
    }
    for text in [
        "› Confirm Restart",
        "1 session(s) still running. Restart anyway?",
        "Restart starts 99.0.0; agents pause for maestro resume.",
        "hold to restart",
    ] {
        assert!(out.contains(text), "{text}:\n{out}");
    }
    // The `y` that opened it does not count: press `y` twice to restart.
    assert!(
        !send(&mut app, KeyCode::Char('y')).await,
        "one press only arms"
    );
    assert!(
        send(&mut app, KeyCode::Char('y')).await,
        "the confirmed hold restarts"
    );
    assert_eq!(
        app.tui_mode,
        TuiMode::Dashboard,
        "a failed restart is not left in the dialog"
    );
}

/// #1489: ⌃Q in Confirm Restart is the quit key again: the dialog becomes
/// the armed quit hold, and a second ⌃Q quits instead of restarting.
#[tokio::test]
async fn ctrl_q_in_confirm_restart_turns_into_quit_hold() {
    let mut app = live_ready_to_restart();
    send(&mut app, KeyCode::Char('y')).await;
    let ctrl_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(matches!(
        handle_key(&mut app, ctrl_q).await,
        KeyAction::Consumed
    ));
    assert!(!super::exit_restarts(&app));
    // #1557: the footer now names the quit hold, not the restart.
    let footer = footer_80x24(&mut app);
    for hint in ["⌃Q hold to quit", "Esc stay"] {
        assert!(footer.contains(hint), "{hint}: {footer}");
    }
    assert!(!footer.contains("restart"), "{footer}");
    assert!(matches!(
        handle_key(&mut app, ctrl_q).await,
        KeyAction::Quit
    ));
}

/// The footer row of a full `ui::draw` at 80x24.
fn footer_80x24(app: &mut App) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    t.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    let out = format!("{}", t.backend());
    out.lines().last().unwrap_or_default().to_string()
}

/// #1489: `y` in the idle Confirm Exit (opened by ⌃C) answers it: it
/// quits, and is not taken as the restart key.
#[tokio::test]
async fn y_in_confirm_exit_quits_not_restarts() {
    let mut app = base_app(TuiMode::Dashboard);
    app.upgrade_state = ready_to_restart();
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    handle_key(&mut app, ctrl_c).await;
    assert_eq!(app.tui_mode, TuiMode::ConfirmExit);
    assert!(!send(&mut app, KeyCode::Char('y')).await, "y restarted");
    assert!(!app.running, "y quits");
}

fn live_ready_to_restart() -> App {
    use crate::session::types::SessionStatus;
    use crate::tui::snapshot_tests::{make_session, promote};
    let mut app = base_app(TuiMode::Dashboard);
    app.pool
        .enqueue(make_session(SessionStatus::Running, Some(7)));
    promote(&mut app);
    app.upgrade_state = ready_to_restart();
    app
}

/// #1266 judge (moved here by #1489): with a restart pending, no live work
/// and no text field, only `y` is the restart key; any other bare key is not.
#[test]
fn ready_to_restart_other_keys_are_not_restart() {
    let mut app = base_app(TuiMode::Dashboard);
    app.upgrade_state = ready_to_restart();
    for code in [KeyCode::Char('n'), KeyCode::Esc, KeyCode::Char('j')] {
        let key = KeyEvent::new(code, KeyModifiers::NONE);
        assert!(!is_restart_key(&app, &key), "{code:?} restarts");
    }
    let y = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(is_restart_key(&app, &y));
}

#[test]
fn ready_to_restart_y_chord_is_not_restart() {
    let mut app = base_app(TuiMode::Dashboard);
    app.upgrade_state = ready_to_restart();
    for m in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        assert!(!is_restart_key(&app, &KeyEvent::new(KeyCode::Char('y'), m)));
    }
}

#[test]
fn y_without_pending_restart_is_not_restart() {
    let app = base_app(TuiMode::Dashboard);
    let y = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(!is_restart_key(&app, &y));
}

/// What a global bare-key handler would change if it fired.
fn global_state(app: &App) -> (std::mem::Discriminant<UpgradeState>, TuiMode, bool, bool) {
    (
        std::mem::discriminant(&app.upgrade_state),
        app.tui_mode,
        app.help_state.is_some(),
        app.running,
    )
}

/// A text-input surface: its name and how to open it.
type Surface = (&'static str, fn() -> App);
/// Every text-input surface the walk covers.
fn text_surfaces() -> [Surface; 19] {
    [
        ("interaction composer", on_interaction),
        ("prompt input", on_prompt_input),
        ("session switcher", on_session_switcher),
        ("issue browser filter", on_issue_browser_filter),
        ("issue launch dialog", on_issue_launch_dialog),
        ("run queue launch dialog", on_run_queue_launch_dialog),
        ("issue wizard basic info", on_issue_wizard_basic_info),
        ("milestone wizard", on_milestone_wizard),
        ("prd edit field", on_prd_edit),
        ("roadmap label filter", || {
            on_roadmap_filter(FilterField::Label)
        }),
        ("roadmap assignee filter", || {
            on_roadmap_filter(FilterField::Assignee)
        }),
        ("help overlay search", on_help_search),
        ("kill confirm", on_kill_confirm),
        ("bypass warning", on_bypass_warning),
        ("run loop stop dialog", on_run_loop_stop),
        ("command palette", on_palette),
        ("team compose name", teams::compose_name_app),
        ("team launch find issue", teams::launch_find_app),
        ("issue wizard blocked-by filter", on_issue_wizard_dep_filter),
    ]
}

#[tokio::test]
async fn global_bare_keys_never_fire_on_any_text_input_surface() {
    let keys = ['u', 'n', 'y', '1', '2', '3', '4', '5', '6', '7'];
    for (name, make) in text_surfaces() {
        for state in [available(), ready_to_restart()] {
            for c in keys {
                let mut app = make();
                app.upgrade_state = state.clone();
                assert!(is_text_input_mode(&app), "{name} is a text field");
                let before = global_state(&app);
                let restarted = send(&mut app, KeyCode::Char(c)).await;
                assert!(!restarted, "{name}: `{c}` restarted maestro");
                assert_eq!(global_state(&app), before, "{name}: `{c}` fired a global");
            }
        }
    }
}

/// The full frame at the laid-out size: cells, styles and the cursor.
fn frame(app: &mut App) -> (ratatui::buffer::Buffer, ratatui::layout::Position) {
    let backend = ratatui::backend::TestBackend::new(AREA.width, AREA.height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::tui::ui::draw(f, app)).unwrap();
    let cursor = terminal.get_cursor_position().unwrap();
    (terminal.backend().buffer().clone(), cursor)
}

/// #1413: ratatui-textarea reads crossterm's `BackTab` as Shift+Tab and
/// inserts a tab. On every text surface Shift+Tab must not type: the frame
/// stays the same, except on the two surfaces where it moves focus back.
#[tokio::test]
async fn shift_tab_never_types_on_any_text_input_surface() {
    let shift_tab = KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);
    for (name, make) in text_surfaces() {
        let mut app = make();
        for c in "ab".chars() {
            send(&mut app, KeyCode::Char(c)).await;
        }
        let mut ring =
            (app.screen_state.prompt_input_screen.as_ref()).map(|s| s.focus_ring.clone());
        let before = frame(&mut app);
        assert!(
            handle_key_under_size_guard(&mut app, shift_tab, AREA)
                .await
                .is_none()
        );
        handle_key(&mut app, shift_tab).await;
        match name {
            "prompt input" => {
                let screen = app.screen_state.prompt_input_screen.as_ref().unwrap();
                let back = ring.as_mut().unwrap().previous();
                assert_eq!(screen.focus_ring.current(), back, "{name}: focus back");
                assert_eq!(screen.editor_text(), "ab", "{name}: no tab typed");
            }
            "issue launch dialog" => {
                use crate::tui::widgets::launch_dialog::LaunchFocus;
                let screen = app.screen_state.issue_browser_screen.as_ref().unwrap();
                let dialog = screen.launch_dialog.as_ref().unwrap();
                assert_eq!(dialog.focus, LaunchFocus::Mode, "{name}: focus back");
                assert_eq!(dialog.editor_text(), "ab", "{name}: no tab typed");
            }
            "run queue launch dialog" => {
                use crate::tui::widgets::launch_dialog::LaunchFocus;
                let screen = app.screen_state.queue_confirmation_screen.as_ref().unwrap();
                let dialog = screen.launch_dialog().unwrap();
                assert_eq!(dialog.focus, LaunchFocus::Mode, "{name}: focus back");
                assert_eq!(dialog.editor_text(), "ab", "{name}: no tab typed");
            }
            "issue wizard basic info" => {
                use crate::tui::screens::issue_wizard::FieldId;
                let wizard = app.screen_state.issue_wizard_screen.as_ref().unwrap();
                assert_eq!(wizard.focused_field(), Some(FieldId::Overview), "{name}");
            }
            _ => assert!(
                frame(&mut app) == before,
                "{name}: Shift+Tab changed the frame"
            ),
        }
        assert!(is_text_input_mode(&app), "{name}: still a text field");
    }
}

/// #1255: inside a text field ⌃K stays the field's; the palette opens only
/// outside one. #1657: except the canonical `Input` (the interaction
/// composer), where ⌃K opens the palette (`ctrl_k_opens_palette_from_focused_input`).
#[tokio::test]
async fn ctrl_k_stays_in_non_input_field() {
    let ctrl_k = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
    for (name, make) in text_surfaces() {
        if name == "command palette" || name == "interaction composer" {
            continue;
        }
        let mut app = make();
        handle_key(&mut app, ctrl_k).await;
        assert!(app.palette.is_none(), "{name}: ⌃K opened the palette");
    }
}

/// #1657: on a screen whose focused field is the canonical `Input`, ⌃K
/// opens the palette instead of deleting to the end of the line, and the
/// palette lists `copy input`. The field is still a text field: `q` types.
#[tokio::test]
async fn ctrl_k_opens_palette_from_focused_input() {
    let mut app = on_interaction();
    for c in "q k".chars() {
        assert!(!send(&mut app, KeyCode::Char(c)).await);
    }
    assert!(app.running, "`q` typed, never quit");
    assert!(is_text_input_mode(&app), "the composer is a text field");
    // Caret at the start: a ⌃K kill-to-end would empty the buffer.
    send(&mut app, KeyCode::Home).await;
    let ctrl_k = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
    handle_key(&mut app, ctrl_k).await;
    let palette = app.palette.as_ref().expect("⌃K opens the palette");
    assert!(
        palette
            .matches()
            .iter()
            .any(|(e, _)| e.label == "copy input")
    );
    let screen = app.screen_state.interaction_screen.as_ref().unwrap();
    assert_eq!(screen.editor_text(), "q k", "⌃K left the buffer alone");
}

/// #1282: the issue wizard's Blocked-by filter (`/`).
fn on_issue_wizard_dep_filter() -> App {
    use crate::tui::screens::issue_wizard::IssueWizardStep;
    let mut app = base_app(TuiMode::IssueWizard);
    let mut wizard = IssueWizardScreen::new();
    wizard.set_step_for_tests(IssueWizardStep::Dependencies);
    wizard.begin_dependency_fetch();
    wizard.apply_dep_issues(Vec::new());
    wizard.open_dep_filter();
    app.screen_state.issue_wizard_screen = Some(wizard);
    app
}
