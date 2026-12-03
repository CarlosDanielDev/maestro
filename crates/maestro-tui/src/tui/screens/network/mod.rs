//! #1491: Network diagnostics, reached from the ⌃K `network` entry.
//! Shows only what a probe measured. With no probe result it says so and
//! shows no number (the owner's rule: never show synthetic numbers as real).

mod probe;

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

/// What one probe run measured. A field left `None` was not measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReading {
    pub reach: Option<Reach>,
    pub latency: Option<Duration>,
    pub auth: Auth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Reached,
    NotReached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    SignedIn,
    NotSignedIn,
    Unknown,
}

/// A reading, or a one-line reason the probe could not measure.
pub type ProbeResult = Result<ProbeReading, String>;

/// Where a measurement comes from. Tests inject a fake; the app runs the
/// probe on the blocking pool (#1610), never in `draw` or `handle_input`.
pub trait NetworkProbe: Send + Sync {
    fn measure(&self) -> ProbeResult;
}

/// A probe that measures nothing. Test apps use it, so no test runs `gh`.
pub struct NoProbe;

impl NetworkProbe for NoProbe {
    fn measure(&self) -> ProbeResult {
        Err("no probe runs in this build".into())
    }
}

/// Hands each opened screen its own probe id, so a result from an earlier
/// screen's probe can be told apart and dropped (#1636).
static NEXT_PROBE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct NetworkScreen {
    /// `None` while the probe runs. Set once by `set_result`.
    result: Option<ProbeResult>,
    /// The id of the probe this screen started. Other results are stale.
    probe_id: u64,
}

impl Default for NetworkScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkScreen {
    /// The screen opens measuring; the probe result arrives later.
    pub fn new() -> Self {
        let probe_id = NEXT_PROBE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            result: None,
            probe_id,
        }
    }

    pub fn probe_id(&self) -> u64 {
        self.probe_id
    }

    pub fn set_result(&mut self, result: ProbeResult) {
        self.result = Some(result);
    }

    /// One `(label, value, measured)` per row. Only a measured value
    /// carries a number; `measured` picks the color.
    fn rows(&self) -> [(&'static str, String, bool); 3] {
        let reading = match &self.result {
            None => return rows_all("measuring"),
            Some(Err(_)) => return rows_all(NOT_MEASURED),
            Some(Ok(reading)) => reading,
        };
        let reach = match reading.reach {
            Some(Reach::Reached) => ("reached".to_string(), true),
            Some(Reach::NotReached) => ("not reached".to_string(), true),
            None => (NOT_MEASURED.to_string(), false),
        };
        let latency = match reading.latency {
            Some(latency) => (format!("{} ms", latency.as_millis()), true),
            None => (NOT_MEASURED.to_string(), false),
        };
        let auth = match reading.auth {
            Auth::SignedIn => ("signed in", true),
            Auth::NotSignedIn => ("not signed in", true),
            Auth::Unknown => ("unknown", false),
        };
        [
            (REACH_LABEL, reach.0, reach.1),
            (LATENCY_LABEL, latency.0, latency.1),
            (AUTH_LABEL, auth.0.to_string(), auth.1),
        ]
    }
}

const NOT_MEASURED: &str = "not measured";
const REACH_LABEL: &str = "Reachability  ";
const LATENCY_LABEL: &str = "gh round trip ";
const AUTH_LABEL: &str = "Auth          ";

fn rows_all(value: &str) -> [(&'static str, String, bool); 3] {
    [REACH_LABEL, LATENCY_LABEL, AUTH_LABEL].map(|label| (label, value.to_string(), false))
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

        let mut lines = vec![
            Line::from(Span::styled(
                "Results come from a GitHub API probe. A number shows only when measured.",
                Style::default().fg(theme.text_secondary),
            )),
            Line::from(""),
        ];
        for (label, value, measured) in self.rows() {
            let color = if measured {
                theme.accent_success
            } else {
                theme.text_muted
            };
            lines.push(Line::from(vec![
                Span::styled(label, Style::default().fg(theme.text_primary)),
                Span::styled(value, Style::default().fg(color)),
            ]));
        }
        if let Some(Err(reason)) = &self.result {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("Why: {}", reason.lines().next().unwrap_or_default()),
                Style::default().fg(theme.text_muted),
            )));
        }
        f.render_widget(Paragraph::new(lines), inner);
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests;

/// The probe `App::new` installs: the real one, except in tests.
pub fn default_probe() -> std::sync::Arc<dyn NetworkProbe> {
    if cfg!(test) {
        std::sync::Arc::new(NoProbe)
    } else {
        std::sync::Arc::new(probe::GhProbe)
    }
}
