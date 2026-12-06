//! Design system: read `docs/tui-design-system.md` before changing TUI code.
//! Reuse what it lists; add new tokens/widgets/helpers to it (CI checks it: `tests/tui_design_system.rs`).

pub mod armed_bar;
mod braille_spinner;
pub mod bypass_indicator;
mod ci_monitor;
pub mod decision_card;
mod dropdown;
mod empty_state;
pub mod failure_list;
pub mod input;
pub mod launch_dialog;
mod list_editor;
mod number_stepper;
pub mod preset_card;
pub mod stats_bar;
mod text_field;
// No production callers since #1725; #973 deletes it.
#[allow(dead_code)]
mod text_input;
mod toggle;
pub mod wizard_frame;

pub use braille_spinner::BrailleSpinner;
pub use ci_monitor::CiMonitorWidget;
pub use dropdown::Dropdown;
pub use empty_state::EmptyState;
pub use list_editor::ListEditor;
pub use number_stepper::NumberStepper;
pub use text_field::TextField;
pub use toggle::Toggle;
pub use wizard_frame::{
    WizardChecklist, WizardFrame, WizardFrameFooter, WizardFrameHeader, WizardLayout,
    WizardStepHeader,
};

use crossterm::event::KeyEvent;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
};

use crate::tui::screens::settings::validation::ValidationFeedback;
use crate::tui::theme::Theme;

pub(crate) fn focused_selection_style(theme: &Theme) -> Style {
    Style::default()
        .fg(theme.selection_fg)
        .bg(theme.selection_bg)
        .add_modifier(Modifier::BOLD | Modifier::REVERSED)
}

/// Action returned by a form widget after handling input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetAction {
    /// No state change occurred.
    None,
    /// The widget's value was changed.
    Changed,
    /// Widget requests the app enter Insert mode.
    RequestInsertMode,
    /// Widget requests the app return to Normal mode.
    RequestNormalMode,
}

/// Enum-dispatch container for all form widget types.
pub enum WidgetKind {
    Toggle(Toggle),
    /// Single-line text setting, backed by the canonical `Input` (#1725).
    TextInput(TextField),
    NumberStepper(NumberStepper),
    Dropdown(Dropdown),
    ListEditor(ListEditor),
    DynamicMap(crate::tui::screens::settings::schema_tab::widgets::DynamicMapWidget),
    DynamicRows(crate::tui::screens::settings::schema_tab::widgets::DynamicRowsWidget),
}

impl WidgetKind {
    pub fn handle_input(&mut self, key: KeyEvent) -> WidgetAction {
        match self {
            Self::Toggle(w) => w.handle_input(key),
            Self::TextInput(w) => w.handle_input(key),
            Self::NumberStepper(w) => w.handle_input(key),
            Self::Dropdown(w) => w.handle_input(key),
            Self::ListEditor(w) => w.handle_input(key),
            Self::DynamicMap(w) => w.handle_input(key),
            Self::DynamicRows(w) => w.handle_input(key),
        }
    }

    /// Bracketed paste (#972): a text field being edited (#1725), or the
    /// dynamic widgets' add-entry modal.
    pub fn handle_paste(&mut self, text: &str) -> WidgetAction {
        match self {
            Self::TextInput(w) => w.handle_paste(text),
            Self::DynamicMap(w) => w.handle_paste(text),
            Self::DynamicRows(w) => w.handle_paste(text),
            _ => WidgetAction::None,
        }
    }

    pub fn draw(
        &self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        focused: bool,
        validation: Option<&ValidationFeedback>,
    ) {
        match self {
            Self::Toggle(w) => w.draw(f, area, theme, focused),
            Self::TextInput(w) => w.draw(f, area, theme, focused, validation),
            Self::NumberStepper(w) => w.draw(f, area, theme, focused, validation),
            Self::Dropdown(w) => w.draw(f, area, theme, focused),
            Self::ListEditor(w) => w.draw(f, area, theme, focused),
            Self::DynamicMap(w) => w.draw(f, area, theme, focused),
            Self::DynamicRows(w) => w.draw(f, area, theme, focused),
        }
    }

    #[allow(dead_code)] // Reason: widget label accessor — standard API surface
    pub fn label(&self) -> &str {
        match self {
            Self::Toggle(w) => &w.label,
            Self::TextInput(w) => &w.label,
            Self::NumberStepper(w) => &w.label,
            Self::Dropdown(w) => &w.label,
            Self::ListEditor(w) => &w.label,
            Self::DynamicMap(w) => &w.label,
            Self::DynamicRows(w) => &w.label,
        }
    }

    /// Walk inner focus one step up. Returns `true` only when the widget
    /// actually moved its internal focus — non-dynamic widgets always
    /// return `false`, letting the outer settings cursor advance instead.
    /// SettingsScreen uses this to keep the Up arrow inside a
    /// DynamicMap/DynamicRows widget until it hits the top boundary.
    pub fn try_focus_prev(&mut self) -> bool {
        match self {
            Self::DynamicMap(w) => w.try_focus_prev(),
            Self::DynamicRows(w) => w.try_focus_prev(),
            _ => false,
        }
    }

    /// Mirror of [`try_focus_prev`] for the Down arrow.
    pub fn try_focus_next(&mut self) -> bool {
        match self {
            Self::DynamicMap(w) => w.try_focus_next(),
            Self::DynamicRows(w) => w.try_focus_next(),
            _ => false,
        }
    }

    pub fn needs_insert_mode(&self) -> bool {
        match self {
            Self::TextInput(w) => w.editing,
            Self::ListEditor(w) => w.editing,
            Self::DynamicMap(w) => w.needs_insert_mode(),
            Self::DynamicRows(w) => w.needs_insert_mode(),
            _ => false,
        }
    }

    /// One or more `(key, label)` hints describing how to edit the focused
    /// widget. Returns a slice so widgets with multiple verbs (DynamicMap
    /// add/del + switch entry) can surface every chord as its own boxed
    /// `[key] label` entry in the keybind bar — collapsing them into a
    /// single string produced unreadable hints like `[a/d/[/]]`.
    pub fn edit_hint(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Toggle(_) => &[("Space", "Toggle")],
            Self::Dropdown(_) => &[("←/→", "Change")],
            Self::NumberStepper(_) => &[("←/→", "Adjust")],
            Self::TextInput(_) => &[("Enter", "Edit")],
            Self::ListEditor(_) => &[("Enter", "Edit list")],
            Self::DynamicMap(w) => w.edit_hint(),
            Self::DynamicRows(w) => w.edit_hint(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_hint_toggle() {
        let w = WidgetKind::Toggle(Toggle::new("x", false));
        assert_eq!(w.edit_hint(), &[("Space", "Toggle")]);
    }

    #[test]
    fn edit_hint_dropdown() {
        let w = WidgetKind::Dropdown(Dropdown::new("x", vec!["a".into()], 0));
        assert_eq!(w.edit_hint(), &[("←/→", "Change")]);
    }

    #[test]
    fn edit_hint_number_stepper() {
        let w = WidgetKind::NumberStepper(NumberStepper::new("x", 1, 0, 10));
        assert_eq!(w.edit_hint(), &[("←/→", "Adjust")]);
    }

    #[test]
    fn edit_hint_text_input() {
        let w = WidgetKind::TextInput(TextField::new("x", ""));
        assert_eq!(w.edit_hint(), &[("Enter", "Edit")]);
    }

    #[test]
    fn edit_hint_list_editor() {
        let w = WidgetKind::ListEditor(ListEditor::new("x", vec![]));
        assert_eq!(w.edit_hint(), &[("Enter", "Edit list")]);
    }
}
