pub mod caveman_row;
mod draw;
mod input;
mod keymap;
mod save_flow;
pub(crate) mod schema_tab;
mod tabs;
pub mod types;
pub mod validation;

pub use types::{SettingsField, SettingsScreen, SettingsTab};

use std::collections::HashMap;

use anyhow::Context;

use crate::config::Config;
use crate::flags::store::FeatureFlags;
use crate::settings::CavemanModeState;
use crate::tui::widgets::WidgetKind;

use self::validation::{ValidationFeedback, ValidationSeverity, build_validator_map};

pub(super) const CAVEMAN_LABEL: &str = "caveman_mode";

/// Find a widget in a tab's field slice by its label. Returns the first
/// match. Used by `sync_widgets_to_config` so reordering widgets in
/// `build_*_fields` cannot silently drop a sync.
pub(super) fn widget_by_label<'a>(
    fields: &'a [SettingsField],
    label: &str,
) -> Option<&'a WidgetKind> {
    fields
        .iter()
        .find(|f| f.widget.label() == label)
        .map(|f| &f.widget)
}

/// Does a field match a lowercased search needle by key path or schema
/// label? Key path is the widget label (the dotted key inside its table).
fn field_matches(field: &SettingsField, needle: &str) -> bool {
    field.widget.label().to_lowercase().contains(needle)
        || field
            .schema
            .is_some_and(|schema| schema.label.to_lowercase().contains(needle))
}

impl SettingsScreen {
    pub fn new(config: Config, flags: FeatureFlags) -> Self {
        let fields_per_tab = tabs::build_fields(&config);
        let validators = build_validator_map();
        let mut screen = Self {
            original_config: config.clone(),
            config,
            config_path: None,
            loaded_text: None,
            // Open on the first alphabetical tab so the sidebar selection
            // matches the visible order from the moment the screen opens.
            active_tab: SettingsTab::ALPHABETICAL_INDICES[0],
            field_index: 0,
            fields_per_tab,
            scroll_offset: 0,
            confirm_discard: false,
            save_flash: None,
            save_review: None,
            auto_merge_confirm: None,
            save_error_flash: None,
            live_preview: false,
            feature_flags: flags,
            flags_selected: 0,
            validators,
            validation_results: HashMap::new(),
            caveman_state: CavemanModeState::Default,
            pending_caveman_toggle: None,
            caveman_status_flash: None,
            sidebar_search: String::new(),
            sidebar_search_active: false,
            role_override_warnings: Vec::new(),
            confirmed_bypass: Default::default(),
        };
        screen.run_all_validations();
        screen
    }

    pub fn with_config_path(mut self, path: std::path::PathBuf) -> Self {
        self.loaded_text = std::fs::read_to_string(&path).ok();
        self.config_path = Some(path);
        self
    }

    pub fn with_caveman_mode(mut self, state: CavemanModeState) -> Self {
        self.set_caveman_state(state);
        self
    }

    pub fn set_caveman_state(&mut self, state: CavemanModeState) {
        let bool_value = state.as_bool().unwrap_or(false);
        self.caveman_state = state;
        let advanced_idx = SettingsTab::ALL
            .iter()
            .position(|t| *t == SettingsTab::Advanced)
            .unwrap_or(0);
        if let Some(fields) = self.fields_per_tab.get_mut(advanced_idx)
            && let Some(field) = fields
                .iter_mut()
                .find(|f| f.widget.label() == CAVEMAN_LABEL)
            && let WidgetKind::Toggle(ref mut toggle) = field.widget
        {
            toggle.value = bool_value;
        }
    }

    pub fn take_pending_caveman_toggle(&mut self) -> Option<bool> {
        self.pending_caveman_toggle.take()
    }

    pub fn show_caveman_status(&mut self, message: impl Into<String>) {
        self.caveman_status_flash = Some((message.into(), std::time::Instant::now()));
    }

    pub fn is_dirty(&self) -> bool {
        self.config != self.original_config
    }

    fn reset_to_original(&mut self) {
        self.config = self.original_config.clone();
        self.fields_per_tab = tabs::build_fields(&self.config);
    }

    /// Cross-entry checks that block a save. They run before the Ctrl+S
    /// review opens, so a blocked save never shows a diff (#1278).
    pub(super) fn validate_cross_entry(&self) -> Result<(), anyhow::Error> {
        // Cross-entry validation gate: surfaces `agents.default` referring to
        // a missing entry (and any future cross-entry rules) in the Save banner.
        self.config
            .agents
            .validate()
            .with_context(|| "settings cross-entry validation".to_string())?;
        // `teams.<id>.extends` referring to an unknown team (#803).
        if !self.config.teams.is_empty() {
            crate::orchestration::team::validate_extends(&self.config.teams)
                .with_context(|| "settings cross-entry validation".to_string())?;
        }
        Ok(())
    }

    fn save_config(&mut self) -> Result<(), anyhow::Error> {
        let Some(path) = self.config_path.as_ref() else {
            tracing::warn!("Settings save attempted with no config_path resolved");
            anyhow::bail!(
                "No config file resolved — cannot save. Run `maestro init` to create one."
            );
        };
        self.validate_cross_entry()?;
        // Soft cross-entry validation for `role_overrides.<role>.<field>`
        // (#908). Records warnings for the Save banner; Save still
        // proceeds — these are soft hints, not hard errors.
        let known_agents: std::collections::BTreeSet<String> =
            self.config.agents.entries.keys().cloned().collect();
        let known_modes: std::collections::BTreeSet<String> =
            self.config.modes.keys().cloned().collect();
        self.role_override_warnings =
            crate::orchestration::team_role_overrides::validate_role_overrides(
                &self.config.teams,
                &known_agents,
                &known_modes,
            );
        self.config
            .save(path)
            .with_context(|| format!("saving settings to {}", path.display()))?;
        self.loaded_text = std::fs::read_to_string(path).ok();
        self.original_config = self.config.clone();
        self.save_flash = Some(std::time::Instant::now());
        self.save_error_flash = None;
        Ok(())
    }

    fn run_all_validations(&mut self) {
        self.validation_results.clear();
        for (&key, validator) in &self.validators {
            let result = validator(&self.config);
            if result.severity != ValidationSeverity::Valid {
                self.validation_results.insert(key, result);
            }
        }
    }

    pub fn has_validation_errors(&self) -> bool {
        self.validation_results.values().any(|v| v.is_error())
    }

    fn validation_error_summary(&self) -> Option<String> {
        let mut errors: Vec<((usize, usize), &ValidationFeedback)> = self
            .validation_results
            .iter()
            .filter(|(_, v)| v.is_error())
            .map(|(k, v)| (*k, v))
            .collect();
        errors.sort_by_key(|&(k, _)| k);
        let first = errors.first()?;
        let ((tab_idx, field_idx), feedback) = *first;
        let tab_label = SettingsTab::ALL
            .get(tab_idx)
            .map(|t| t.label())
            .unwrap_or("?");
        let field_label = self
            .fields_per_tab
            .get(tab_idx)
            .and_then(|fs| fs.get(field_idx))
            .map(|f| f.widget.label())
            .unwrap_or("?");
        let msg = if feedback.message.is_empty() {
            "validation failed"
        } else {
            feedback.message.as_str()
        };
        let mut summary = format!("{}.{}: {}", tab_label, field_label, msg);
        if errors.len() > 1 {
            summary.push_str(&format!(" (+{} more)", errors.len() - 1));
        }
        Some(summary)
    }

    fn feedback_for(&self, tab: usize, field: usize) -> Option<&ValidationFeedback> {
        self.validation_results.get(&(tab, field))
    }

    /// One-line Save-banner summary for the role-override warnings
    /// collected on the most recent Save. Returns `None` when no
    /// warnings are pending. Lists the first structured path verbatim
    /// + "(+N more)" when several warnings exist (#908).
    pub(crate) fn role_override_warnings_summary(&self) -> Option<String> {
        let first = self.role_override_warnings.first()?;
        let mut summary = first.structured_path();
        let extra = self.role_override_warnings.len().saturating_sub(1);
        if extra > 0 {
            summary.push_str(&format!(" (+{extra} more)"));
        }
        Some(summary)
    }

    /// Test-only injector — snapshot tests use this to bypass the full
    /// Save lifecycle when verifying the banner-summary path.
    #[cfg(test)]
    pub(crate) fn set_role_override_warnings_for_test(
        &mut self,
        warnings: Vec<crate::orchestration::team_role_overrides::RoleOverrideWarning>,
    ) {
        self.role_override_warnings = warnings;
    }

    /// Warnings-by-label lookup used by `draw_fields` to thread inline
    /// `ValidationFeedback::warning` glyphs down through the nested
    /// `role_overrides` editor (#909). Keys are
    /// `RoleOverrideWarning::structured_path()` strings; they line up
    /// byte-for-byte with the widget labels produced by
    /// `entry_state::label_for(section_path, id, key)`, so the inner
    /// `WidgetKind::draw` call can look up its own warning by label.
    ///
    /// The message is run through `sanitize_for_terminal` because the
    /// warning value comes from on-disk TOML and ratatui's
    /// `Paragraph` passes ANSI ESC and other C0/C1 controls straight
    /// to the back-buffer. Mirrors the sibling Save-banner path which
    /// sanitizes via the same helper.
    ///
    /// The known-id sets are rebuilt per render because the user can
    /// add/remove agents and modes in the same Settings session. The
    /// set sizes are bounded by `[agents.*]` / `[modes.*]` keys (≤ ~30
    /// typical) so the per-render allocation is negligible (#912).
    pub(crate) fn build_role_override_lookup(&self) -> HashMap<String, ValidationFeedback> {
        use crate::orchestration::team_role_overrides::RoleOverrideField;
        use crate::tui::screens::sanitize_for_terminal;
        let known_agents: std::collections::BTreeSet<String> =
            self.config.agents.entries.keys().cloned().collect();
        let known_modes: std::collections::BTreeSet<String> =
            self.config.modes.keys().cloned().collect();
        self.role_override_warnings
            .iter()
            .map(|w| {
                let known = match w.field {
                    RoleOverrideField::Agent | RoleOverrideField::FallbackAgent => &known_agents,
                    RoleOverrideField::Mode => &known_modes,
                };
                (
                    w.structured_path(),
                    ValidationFeedback::warning(sanitize_for_terminal(&w.message(known))),
                )
            })
            .collect()
    }

    pub fn active_tab(&self) -> SettingsTab {
        SettingsTab::ALL[self.active_tab]
    }

    fn current_fields(&self) -> &[SettingsField] {
        &self.fields_per_tab[self.active_tab]
    }

    #[allow(dead_code)] // Reason: mutable field access for inline editing
    fn current_fields_mut(&mut self) -> &mut [SettingsField] {
        &mut self.fields_per_tab[self.active_tab]
    }

    fn field_count(&self) -> usize {
        self.current_fields().len()
    }

    /// Position of the currently active tab inside
    /// [`SettingsTab::ALPHABETICAL_INDICES`]. Returns 0 if the active tab
    /// is somehow missing from the alphabetical view (should be unreachable
    /// while ALPHABETICAL_INDICES mirrors ALL).
    #[allow(dead_code)] // reserved for follow-up that unifies Tab key with sidebar order
    pub(super) fn alphabetical_position(&self) -> usize {
        SettingsTab::ALPHABETICAL_INDICES
            .iter()
            .position(|&idx| idx == self.active_tab)
            .unwrap_or(0)
    }

    /// Subset of [`SettingsTab::ALPHABETICAL_INDICES`] that the sidebar
    /// search keeps (case-insensitive substring). A category stays when its
    /// tab label matches or one of its fields matches by key path or schema
    /// label (#1278). Empty search returns all alphabetical indices.
    pub(super) fn sidebar_visible_indices(&self) -> Vec<usize> {
        if self.sidebar_search.is_empty() {
            return SettingsTab::ALPHABETICAL_INDICES.to_vec();
        }
        let needle = self.sidebar_search.to_lowercase();
        SettingsTab::ALPHABETICAL_INDICES
            .iter()
            .copied()
            .filter(|&idx| {
                SettingsTab::ALL[idx]
                    .label()
                    .to_lowercase()
                    .contains(&needle)
                    || self.fields_per_tab[idx]
                        .iter()
                        .any(|field| field_matches(field, &needle))
            })
            .collect()
    }

    // Tab navigation always walks alphabetical order so the on-screen
    // sidebar position matches what `Tab` advances to. Filtered search
    // narrows the walk to visible matches only.
    fn next_tab(&mut self) {
        let visible = self.sidebar_visible_indices();
        if visible.is_empty() {
            return;
        }
        let pos = visible
            .iter()
            .position(|&idx| idx == self.active_tab)
            .unwrap_or(0);
        self.active_tab = visible[(pos + 1) % visible.len()];
        self.field_index = 0;
        self.scroll_offset = 0;
        self.flags_selected = 0;
    }

    fn prev_tab(&mut self) {
        let visible = self.sidebar_visible_indices();
        if visible.is_empty() {
            return;
        }
        let pos = visible
            .iter()
            .position(|&idx| idx == self.active_tab)
            .unwrap_or(0);
        let prev = if pos == 0 { visible.len() - 1 } else { pos - 1 };
        self.active_tab = visible[prev];
        self.field_index = 0;
        self.scroll_offset = 0;
        self.flags_selected = 0;
    }

    /// Jump to a named tab: the budget gate's `b` opens Budget (#1276).
    /// Tests use it too, instead of counting Tab keystrokes.
    pub(crate) fn jump_to_tab(&mut self, tab: SettingsTab) {
        if let Some(idx) = SettingsTab::ALL.iter().position(|t| *t == tab) {
            self.active_tab = idx;
            self.field_index = 0;
            self.scroll_offset = 0;
            self.flags_selected = 0;
        }
    }

    /// Move `active_tab` onto the first visible tab when the current
    /// active is filtered out by the sidebar search. Call after every
    /// modification of `sidebar_search` so the user never loses sight
    /// of which tab is selected.
    pub(super) fn clamp_active_to_visible(&mut self) {
        let visible = self.sidebar_visible_indices();
        if visible.is_empty() {
            return;
        }
        if !visible.contains(&self.active_tab) {
            self.active_tab = visible[0];
            self.field_index = 0;
            self.scroll_offset = 0;
            self.flags_selected = 0;
        }
    }

    fn active_widget_needs_insert(&self) -> bool {
        self.current_fields()
            .get(self.field_index)
            .is_some_and(|f| f.widget.needs_insert_mode())
    }

    /// Synchronize widget values back into the Config struct.
    pub fn sync_widgets_to_config(&mut self) {
        tabs::sync_widgets_to_config(self);
    }
}

#[cfg(test)]
mod tests;
