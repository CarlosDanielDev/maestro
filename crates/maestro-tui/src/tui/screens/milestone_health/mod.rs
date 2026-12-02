//! Milestone review (#500, #1283).
//!
//! Read-only DOR + dependency-graph review for an existing milestone:
//! Findings, then a Changes step with per-change selection and one armed
//! write that is skipped when the description changed on GitHub.

pub mod changes;
pub mod diff;
pub mod draw;
pub mod format;
pub mod review_draw;
pub mod state;

pub use state::{HealthInput, HealthScreenState, HealthSideEffect, HealthStep};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{Frame, layout::Rect};

use crate::provider::types::{Issue, Milestone};
use crate::tui::app::TuiCommand;
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBindingGroup, KeymapProvider};
use crate::tui::screens::{Screen, ScreenAction};
use crate::tui::theme::Theme;

pub struct MilestoneHealthScreen {
    pub state: HealthScreenState,
    pub scroll: u16,
    pending_command: Option<TuiCommand>,
}

impl Default for MilestoneHealthScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl MilestoneHealthScreen {
    pub fn new() -> Self {
        Self {
            state: HealthScreenState::new(),
            scroll: 0,
            pending_command: None,
        }
    }

    fn apply_side_effect(&mut self, eff: HealthSideEffect) -> ScreenAction {
        match eff {
            HealthSideEffect::None => ScreenAction::None,
            HealthSideEffect::Pop => ScreenAction::Pop,
            HealthSideEffect::DispatchFetchMilestones => {
                self.scroll = 0;
                self.pending_command = Some(TuiCommand::FetchMilestones);
                ScreenAction::None
            }
            HealthSideEffect::DispatchFetchIssues { .. } => {
                self.scroll = 0;
                // Pull the cached milestone the reducer just stored on
                // the Loading step. Avoids a redundant `list_milestones`
                // round trip in the background task.
                if let HealthStep::Loading {
                    milestone: Some(m), ..
                } = &self.state.step
                {
                    self.pending_command = Some(TuiCommand::FetchMilestoneHealthIssues {
                        milestone: m.clone(),
                    });
                }
                ScreenAction::None
            }
            HealthSideEffect::DispatchPatch {
                milestone_number,
                description,
                expected,
            } => {
                self.scroll = 0;
                self.pending_command = Some(TuiCommand::PatchMilestoneDescription {
                    milestone_number,
                    description,
                    expected,
                });
                ScreenAction::None
            }
        }
    }

    /// Take the most recent pending command, if any.
    pub fn take_pending_command(&mut self) -> Option<TuiCommand> {
        self.pending_command.take()
    }

    pub fn apply_milestones_loaded(
        &mut self,
        result: anyhow::Result<Vec<Milestone>>,
    ) -> Option<TuiCommand> {
        let _ = self.state.transition(HealthInput::MilestonesLoaded(result));
        self.pending_command.take()
    }

    pub fn apply_issues_fetched(
        &mut self,
        result: anyhow::Result<(Milestone, Vec<Issue>)>,
    ) -> Option<TuiCommand> {
        let _ = self.state.transition(HealthInput::DataFetched(result));
        self.pending_command.take()
    }

    pub fn apply_patch_result(
        &mut self,
        result: anyhow::Result<crate::milestone_health::write::WriteOutcome>,
    ) {
        let _ = self.state.transition(HealthInput::DataPatched(result));
    }
}

impl KeymapProvider for MilestoneHealthScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        Vec::new()
    }
}

impl Screen for MilestoneHealthScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        let key_code = match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                ..
            }) => *code,
            _ => return ScreenAction::None,
        };

        if matches!(
            self.state.step,
            HealthStep::Report { .. } | HealthStep::Changes { .. }
        ) && matches!(key_code, KeyCode::PageUp | KeyCode::PageDown)
        {
            self.state.disarm();
            match key_code {
                KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(8),
                KeyCode::PageDown => self.scroll = self.scroll.saturating_add(8),
                _ => {}
            }
            return ScreenAction::None;
        }

        let eff = self.state.transition(HealthInput::Key(key_code));
        self.apply_side_effect(eff)
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        crate::tui::screens::milestone_health::draw::draw(f, area, theme, self, 0);
    }

    fn footer_hints(&self) -> Vec<(&'static str, &'static str)> {
        draw::footer_hints(&self.state.step)
    }
}
