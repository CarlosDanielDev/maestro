//! #1491: Network diagnostics, reached from the ⌃K `network` entry.
//! Shows only what a probe measured. With no probe result it says so and
//! shows no number (the owner's rule: never show synthetic numbers as real).

use std::time::Duration;

use super::{Screen, ScreenAction};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::theme::Theme;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

/// Where a measurement comes from. Tests inject a fake; the app injects
/// `NoProbe` until a real probe exists.
pub trait NetworkProbe {
    /// The measured latency, or `None` when nothing was measured.
    fn latency(&self) -> Option<Duration>;
}

/// The probe the app uses today: it measures nothing.
pub struct NoProbe;

impl NetworkProbe for NoProbe {
    fn latency(&self) -> Option<Duration> {
        None
    }
}

pub struct NetworkScreen {
    /// Read once when the screen opens, so a draw never measures.
    latency: Option<Duration>,
}

impl NetworkScreen {
    pub fn new(probe: &dyn NetworkProbe) -> Self {
        Self {
            latency: probe.latency(),
        }
    }
}

impl KeymapProvider for NetworkScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        vec![KeyBindingGroup {
            title: "Actions",
            bindings: vec![KeyBinding {
                key: "Esc",
                description: "Back",
            }],
        }]
    }
}

impl Screen for NetworkScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        if let Event::Key(KeyEvent {
            code: KeyCode::Esc,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            return ScreenAction::Pop;
        }
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = theme.styled_block("Network diagnostics", true);
        let inner = block.inner(area);
        f.render_widget(block, area);

        let value = match self.latency {
            Some(latency) => Span::styled(
                format!("{} ms", latency.as_millis()),
                Style::default().fg(theme.accent_success),
            ),
            None => Span::styled(
                "not measured: no probe runs in this build yet",
                Style::default().fg(theme.text_muted),
            ),
        };
        let lines = vec![
            Line::from(Span::styled(
                "Results come from a probe. A number shows only when one measured it.",
                Style::default().fg(theme.text_secondary),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled("GitHub API  ", Style::default().fg(theme.text_primary)),
                value,
            ]),
        ];
        f.render_widget(Paragraph::new(lines), inner);
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    struct FakeProbe(Option<Duration>);

    impl NetworkProbe for FakeProbe {
        fn latency(&self) -> Option<Duration> {
            self.0
        }
    }

    /// Every cell of an 80x24 draw, as one string.
    fn rendered(screen: &mut NetworkScreen) -> String {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let theme = Theme::dark();
        terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    #[test]
    fn network_view_shows_fake_probe_latency() {
        let probe = FakeProbe(Some(Duration::from_millis(42)));
        let mut screen = NetworkScreen::new(&probe);

        assert!(rendered(&mut screen).contains("42 ms"));
    }

    #[test]
    fn network_view_without_probe_result_shows_no_number() {
        let mut screen = NetworkScreen::new(&NoProbe);

        let text = rendered(&mut screen);
        assert!(text.contains("not measured"));
        assert!(!text.contains(" ms"));
    }
}
