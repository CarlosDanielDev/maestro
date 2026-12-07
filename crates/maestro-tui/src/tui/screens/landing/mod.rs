pub(crate) mod draw;
pub mod types;

pub use types::{LandingTarget, MENU_ITEMS};

use super::{Screen, ScreenAction};
use crate::mascot::{MascotState, MascotStyle};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::navigation::registry::Chord;
use crate::tui::theme::Theme;
use crossterm::event::{Event, KeyCode};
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
    /// #1698: no key reaches this screen. `TuiMode::Landing` (Home) routes
    /// to Mission Control in `screen_dispatch::dispatch_to_active_screen`;
    /// `home_keys_never_need_the_landing_screen` pins it.
    fn handle_input(&mut self, _event: &Event, _mode: InputMode) -> ScreenAction {
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_impl(f, area, theme);
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::TuiMode;
    use ratatui::{Terminal, backend::TestBackend};

    /// Drives the real `Screen::draw`.
    fn draw_at(s: &mut LandingScreen, width: u16, height: u16) {
        let theme = Theme::dark();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| s.draw(f, f.area(), &theme)).unwrap();
    }

    #[test]
    fn new_starts_with_first_entry_selected() {
        let s = LandingScreen::new();
        assert_eq!(s.selected, 0);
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
        s.trigger_network_measurement();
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

    // I-2: menu contains the milestone-health entry (#500).
    #[test]
    fn landing_menu_contains_milestone_health_entry() {
        let item = MENU_ITEMS.iter().find(|m| m.shortcut == 'h');
        assert!(item.is_some());
        let item = item.unwrap();
        assert_eq!(item.label, "Milestone Review");
        assert_eq!(item.target, LandingTarget::Push(TuiMode::MilestoneHealth));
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

    /// #1698: Home (`TuiMode::Landing`) answers keys through Mission Control,
    /// never through this screen: with no `LandingScreen` at all, `d` still
    /// opens the Dashboard and `j` is still answered.
    #[test]
    fn home_keys_never_need_the_landing_screen() {
        use crate::tui::app::TuiMode;
        use crate::tui::screen_dispatch::dispatch_to_active_screen;
        use crossterm::event::{KeyEvent, KeyModifiers};

        let mut app = crate::tui::make_test_app("landing-1698-route");
        app.screen_state.landing_screen = None;
        app.tui_mode = TuiMode::Landing;
        let key = |c| Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        assert_eq!(
            dispatch_to_active_screen(&mut app, &key('d')),
            Some(ScreenAction::Push(TuiMode::Dashboard))
        );
        assert!(dispatch_to_active_screen(&mut app, &key('j')).is_some());
    }
}
