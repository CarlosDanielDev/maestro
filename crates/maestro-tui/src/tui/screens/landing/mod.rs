pub(crate) mod draw;
pub mod types;

pub use types::{LandingTarget, MENU_ITEMS};

use super::{Screen, ScreenAction};
use crate::mascot::{MascotState, MascotStyle};
use crate::tui::app::TuiMode;
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::navigation::registry::Chord;
use crate::tui::theme::Theme;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{Frame, layout::Rect};

const NETWORK_MEASURE_TICKS: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NetworkMeasureState {
    Standby,
    Measuring { tick: usize },
    Last { tick: usize },
}

/// Persistent landing screen — replaces the timed splash. Shows mascot +
/// logo + version, with a 5-item menu underneath that routes the user
/// into Dashboard, the wizards, the stats screen, or Quit.
pub struct LandingScreen {
    pub selected: usize,
    pub(super) mascot_state: MascotState,
    pub(super) mascot_frame: usize,
    pub(super) mascot_style: MascotStyle,
    pub(super) animation_tick: usize,
    pub(super) network_measure_started: Option<usize>,
    pub(super) last_network_measure_tick: Option<usize>,
    /// Set on every draw: `[w]` only measures while the Internet panel shows.
    pub(super) network_panel_visible: bool,
}

impl LandingScreen {
    pub fn new() -> Self {
        Self {
            selected: 0,
            mascot_state: MascotState::Idle,
            mascot_frame: 0,
            mascot_style: MascotStyle::default(),
            animation_tick: 0,
            network_measure_started: None,
            last_network_measure_tick: None,
            network_panel_visible: false,
        }
    }

    pub fn set_mascot(&mut self, state: MascotState, frame: usize, style: MascotStyle) {
        self.mascot_state = state;
        self.mascot_frame = frame;
        self.mascot_style = style;
    }

    pub fn set_animation_context(&mut self, tick: usize) {
        self.animation_tick = tick;
        if let Some(started) = self.network_measure_started {
            let elapsed = self.animation_tick.saturating_sub(started);
            if elapsed < NETWORK_MEASURE_TICKS {
                self.last_network_measure_tick = Some(elapsed);
            } else {
                self.network_measure_started = None;
            }
        }
    }

    pub fn trigger_network_measurement(&mut self) {
        self.network_measure_started = Some(self.animation_tick);
        self.last_network_measure_tick = Some(0);
    }

    pub(super) fn network_measure_state(&self) -> NetworkMeasureState {
        if let Some(started) = self.network_measure_started {
            let elapsed = self.animation_tick.saturating_sub(started);
            if elapsed < NETWORK_MEASURE_TICKS {
                return NetworkMeasureState::Measuring { tick: elapsed };
            }
        }
        if let Some(tick) = self.last_network_measure_tick {
            return NetworkMeasureState::Last { tick };
        }
        NetworkMeasureState::Standby
    }

    fn dispatch_index(&self, idx: usize) -> ScreenAction {
        match MENU_ITEMS[idx].target {
            LandingTarget::Push(mode) => ScreenAction::Push(mode),
        }
    }
}

impl Default for LandingScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// #1264: Home keys are Mission Control's (`home::mission`); the landing
/// screen still lends Home its help entry.
impl KeymapProvider for LandingScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        // #1398: one row per Home action letter, named as Home draws it.
        let letters = crate::tui::screens::home::mission::actions()
            .into_iter()
            .map(|a| KeyBinding {
                key: Chord::key(KeyCode::Char(a.key)).label(),
                description: a.label,
            });
        let mut bindings = vec![
            KeyBinding {
                key: "j/Down",
                description: "Next row",
            },
            KeyBinding {
                key: "k/Up",
                description: "Previous row",
            },
            KeyBinding {
                key: "Enter",
                description: "Open the selected row",
            },
            KeyBinding {
                key: "Tab",
                description: "Switch Needs you / Actions",
            },
        ];
        bindings.extend(letters);
        bindings.push(KeyBinding {
            key: "n",
            description: "Release notes",
        });
        vec![KeyBindingGroup {
            title: "Home",
            bindings,
        }]
    }
}

impl Screen for LandingScreen {
    fn handle_input(&mut self, event: &Event, mode: InputMode) -> ScreenAction {
        if let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            if mode == InputMode::Insert {
                return ScreenAction::None;
            }

            if matches!(code, KeyCode::Char('n')) {
                return ScreenAction::Push(TuiMode::ReleaseNotes);
            }

            if matches!(code, KeyCode::Char('w') | KeyCode::Char('W')) {
                if self.network_panel_visible {
                    self.trigger_network_measurement();
                }
                return ScreenAction::None;
            }

            if let KeyCode::Char(c) = code
                && let Some(idx) = MENU_ITEMS.iter().position(|item| item.shortcut == *c)
            {
                self.selected = idx;
                return self.dispatch_index(idx);
            }

            match code {
                KeyCode::Char('j') | KeyCode::Down if self.selected + 1 < MENU_ITEMS.len() => {
                    self.selected += 1;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.selected = self.selected.saturating_sub(1);
                }
                KeyCode::Enter => return self.dispatch_index(self.selected),
                _ => {}
            }
        }
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.network_panel_visible = draw::console_tier(area) == Some(draw::ConsoleTier::Full);
        self.draw_impl(f, area, theme);
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests {
    /// #1698: Home (`TuiMode::Landing`) routes keys to Mission Control
    /// (`screen_dispatch::dispatch_to_active_screen`), so no key pressed
    /// through `handle_key` reaches `LandingScreen::handle_input`: its
    /// selection never moves and `w` never starts a measurement.
    #[tokio::test]
    async fn landing_handle_input_is_unreachable_through_handle_key() {
        use crate::tui::input_handler::handle_key;
        use crossterm::event::{KeyEvent, KeyModifiers};

        let keys = [
            KeyCode::Char('j'),
            KeyCode::Down,
            KeyCode::Char('w'),
            KeyCode::Char('W'),
            KeyCode::Enter,
            KeyCode::Char('d'),
            KeyCode::Char('n'),
        ];
        for key in keys {
            let mut app = crate::tui::make_test_app("landing-1698-dead");
            let mut s = LandingScreen::new();
            s.network_panel_visible = true;
            app.screen_state.landing_screen = Some(s);
            app.tui_mode = TuiMode::Landing;
            handle_key(&mut app, KeyEvent::new(key, KeyModifiers::NONE)).await;
            let s = app.screen_state.landing_screen.as_ref().unwrap();
            assert_eq!(s.selected, 0, "{key:?} moved the LandingScreen selection");
            assert_eq!(
                s.network_measure_started, None,
                "{key:?} started a LandingScreen measurement"
            );
        }
    }

    use super::*;
    use crate::tui::app::TuiMode;
    use crate::tui::screens::test_helpers::key_event;
    use ratatui::{Terminal, backend::TestBackend};

    /// Drives the real `Screen::draw`, which records whether the Internet
    /// panel is visible (`draw_impl_for_test` does not).
    fn draw_at(s: &mut LandingScreen, width: u16, height: u16) {
        let theme = Theme::dark();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| s.draw(f, f.area(), &theme)).unwrap();
    }

    fn press_w(s: &mut LandingScreen) -> ScreenAction {
        s.handle_input(&key_event(KeyCode::Char('w')), InputMode::Normal)
    }

    #[test]
    fn w_before_any_draw_is_ignored() {
        let mut s = LandingScreen::new();
        assert_eq!(press_w(&mut s), ScreenAction::None);
        assert_eq!(s.network_measure_state(), NetworkMeasureState::Standby);
    }

    #[test]
    fn w_is_ignored_at_110x32_where_the_internet_panel_is_hidden() {
        let mut s = LandingScreen::new();
        draw_at(&mut s, 110, 32);
        assert_eq!(press_w(&mut s), ScreenAction::None);
        assert_eq!(s.network_measure_state(), NetworkMeasureState::Standby);
    }

    #[test]
    fn w_starts_measuring_at_150x40_where_the_internet_panel_is_drawn() {
        let mut s = LandingScreen::new();
        draw_at(&mut s, 150, 40);
        assert_eq!(press_w(&mut s), ScreenAction::None);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Measuring { tick: 0 }
        );
    }

    #[test]
    fn w_is_ignored_again_after_shrinking_from_full_to_medium() {
        let mut s = LandingScreen::new();
        draw_at(&mut s, 150, 40);
        draw_at(&mut s, 110, 32);
        assert_eq!(press_w(&mut s), ScreenAction::None);
        assert_eq!(s.network_measure_state(), NetworkMeasureState::Standby);
    }

    #[test]
    fn new_starts_with_first_entry_selected() {
        let s = LandingScreen::new();
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn j_advances_selection() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
        assert_eq!(s.selected, 1);
    }

    #[test]
    fn down_advances_selection() {
        let mut s = LandingScreen::new();
        s.handle_input(&key_event(KeyCode::Down), InputMode::Normal);
        assert_eq!(s.selected, 1);
    }

    #[test]
    fn j_does_not_overflow_past_last() {
        let mut s = LandingScreen::new();
        for _ in 0..MENU_ITEMS.len() + 5 {
            s.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        }
        assert_eq!(s.selected, MENU_ITEMS.len() - 1);
    }

    #[test]
    fn k_does_not_underflow_at_zero() {
        let mut s = LandingScreen::new();
        s.handle_input(&key_event(KeyCode::Char('k')), InputMode::Normal);
        s.handle_input(&key_event(KeyCode::Char('k')), InputMode::Normal);
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn enter_on_first_item_pushes_dashboard() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::Dashboard));
    }

    #[test]
    fn enter_on_last_item_pushes_confirm_exit() {
        let mut s = LandingScreen::new();
        for _ in 0..MENU_ITEMS.len() - 1 {
            s.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        }
        let action = s.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::ConfirmExit));
    }

    #[test]
    fn shortcut_d_pushes_dashboard() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('d')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::Dashboard));
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn shortcut_i_pushes_issue_wizard() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('i')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::IssueWizard));
    }

    #[test]
    fn shortcut_m_pushes_milestone_wizard() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('m')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::MilestoneWizard));
    }

    #[test]
    fn shortcut_s_pushes_project_stats() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('s')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::ProjectStats));
    }

    #[test]
    fn shortcut_q_pushes_confirm_exit() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('q')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::ConfirmExit));
    }

    #[test]
    fn shortcut_n_pushes_release_notes() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('n')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::ReleaseNotes));
    }

    #[test]
    fn shortcut_w_starts_network_measurement() {
        let mut s = LandingScreen::new();
        s.network_panel_visible = true; // #1218: [w] only works while the Internet panel shows
        s.set_animation_context(42);
        let action = s.handle_input(&key_event(KeyCode::Char('w')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Measuring { tick: 0 }
        );
        s.set_animation_context(45);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Measuring { tick: 3 }
        );
    }

    #[test]
    fn shortcut_uppercase_w_starts_network_measurement() {
        let mut s = LandingScreen::new();
        s.network_panel_visible = true; // #1218
        let action = s.handle_input(&key_event(KeyCode::Char('W')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Measuring { tick: 0 }
        );
    }

    #[test]
    fn network_measurement_expiry_keeps_last_sample() {
        let mut s = LandingScreen::new();
        s.set_animation_context(10);
        s.trigger_network_measurement();
        s.set_animation_context(10 + NETWORK_MEASURE_TICKS - 1);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Measuring {
                tick: NETWORK_MEASURE_TICKS - 1
            }
        );
        s.set_animation_context(10 + NETWORK_MEASURE_TICKS);
        assert_eq!(
            s.network_measure_state(),
            NetworkMeasureState::Last {
                tick: NETWORK_MEASURE_TICKS - 1
            }
        );
    }

    fn rendered_text(s: &mut LandingScreen, width: u16, height: u16) -> String {
        let theme = Theme::dark();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| s.draw(f, f.area(), &theme)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn landing_network_chart_shows_not_measured() {
        let mut s = LandingScreen::new();
        draw_at(&mut s, 150, 40);
        press_w(&mut s);
        let text = rendered_text(&mut s, 150, 40);
        assert!(text.contains("not measured"));
        assert!(!text.contains("KiB/s"));
        assert!(!text.contains("Byte/s"));
    }

    #[test]
    fn landing_network_standby_text_unchanged() {
        let mut s = LandingScreen::new();
        let text = rendered_text(&mut s, 150, 40);
        assert!(text.contains("press [w] measure"));
    }

    // I-1: milestone health entry point (#500).
    #[test]
    fn shortcut_h_pushes_milestone_health() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('h')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::MilestoneHealth));
    }

    // I-2: menu contains the milestone-health entry (#500).
    #[test]
    fn landing_menu_contains_milestone_health_entry() {
        let item = MENU_ITEMS.iter().find(|m| m.shortcut == 'h');
        assert!(item.is_some());
        let item = item.unwrap();
        assert_eq!(item.label, "Milestone Review");
        assert_eq!(item.target, LandingTarget::Push(TuiMode::MilestoneHealth));
    }

    // #1054: the adopt-picker entry point.
    #[test]
    fn shortcut_a_pushes_adopt_picker() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('a')), InputMode::Normal);
        assert_eq!(action, ScreenAction::Push(TuiMode::AdoptPicker));
    }

    #[test]
    fn landing_menu_contains_adopt_entry() {
        let item = MENU_ITEMS.iter().find(|m| m.shortcut == 'a');
        assert!(item.is_some());
        let item = item.unwrap();
        assert_eq!(item.label, "Adopt Session");
        assert_eq!(item.target, LandingTarget::Push(TuiMode::AdoptPicker));
    }

    #[test]
    fn unknown_letter_returns_none() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Char('z')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
    }

    #[test]
    fn enter_in_insert_mode_is_ignored() {
        let mut s = LandingScreen::new();
        let action = s.handle_input(&key_event(KeyCode::Enter), InputMode::Insert);
        assert_eq!(action, ScreenAction::None);
    }

    #[test]
    fn desired_input_mode_is_normal() {
        let s = LandingScreen::new();
        assert_eq!(s.desired_input_mode(), Some(InputMode::Normal));
    }

    #[test]
    fn landing_screen_set_mascot_propagates_style() {
        let mut s = LandingScreen::new();
        s.set_mascot(MascotState::Idle, 0, MascotStyle::Sprite);
        assert_eq!(s.mascot_style, MascotStyle::Sprite);
        s.set_mascot(MascotState::Idle, 0, MascotStyle::Ascii);
        assert_eq!(s.mascot_style, MascotStyle::Ascii);
    }
}
