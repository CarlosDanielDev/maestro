use crate::tui::ds::confirm::{ConfirmOutcome, TypedConfirm};
use crate::tui::navigation::InputMode;
use crate::tui::theme::Theme;
use crate::tui::widgets::WidgetAction;
use crate::tui::widgets::WidgetKind;
use anyhow::Context;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect};

use super::{SettingsScreen, SettingsTab};
use crate::tui::screens::{Screen, ScreenAction};

impl SettingsScreen {
    /// The "discard unsaved changes?" confirm is showing (#1263: the log
    /// drawer hides under it).
    pub(crate) fn confirm_discard_open(&self) -> bool {
        self.confirm_discard
    }
}

impl SettingsScreen {
    /// Ctrl+S: open the review of what the save would write. Without a
    /// config path there is no file to review, so the save runs and fails
    /// as before.
    fn open_save_review(&mut self) -> ScreenAction {
        if let Err(e) = self.validate_cross_entry() {
            return self.report_save_error(e);
        }
        let Some(path) = self.config_path.clone() else {
            return self.commit_save();
        };
        if self.disk_changed_since_load(&path) {
            return self.report_save_error(stale_file_error(&path));
        }
        match self.review_diff(&path) {
            Ok((lines, truncated)) => {
                self.save_review = Some(super::types::SaveReview {
                    lines,
                    truncated,
                    armed: crate::tui::ds::armed::ArmedEnter::new(),
                });
                ScreenAction::None
            }
            Err(e) => self.report_save_error(e),
        }
    }

    /// The diff from the file on disk to what `save` would write. Uses the
    /// comment-preserving writer, so the diff shows what the save really
    /// changes, comments included.
    fn review_diff(
        &self,
        path: &std::path::Path,
    ) -> Result<
        (
            Vec<crate::tui::screens::milestone_health::diff::DiffLine>,
            bool,
        ),
        anyhow::Error,
    > {
        use crate::tui::screens::milestone_health::diff::{MAX_LINES, diff_lines};
        let disk = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                return Err(anyhow::Error::new(e))
                    .with_context(|| format!("reading {}", path.display()));
            }
        };
        // Same rule as `Config::save`: an empty or missing file is written whole.
        let next = if disk.trim().is_empty() {
            toml::to_string_pretty(&self.config).context("serializing config to TOML")?
        } else {
            self.config.save_into_str(&disk)?
        };
        let truncated = disk.lines().count() > MAX_LINES || next.lines().count() > MAX_LINES;
        Ok((diff_lines(&disk, &next), truncated))
    }

    /// Keys while the review is open: Enter (or Ctrl+S) arms, and a second
    /// one within the window saves. Esc closes the review. Any other key disarms.
    fn handle_save_review_key(&mut self, code: &KeyCode, modifiers: &KeyModifiers) -> ScreenAction {
        use crate::tui::ds::armed::EnterOutcome;
        let commit_key = match code {
            KeyCode::Enter => modifiers.is_empty(),
            KeyCode::Char('s') => *modifiers == KeyModifiers::CONTROL,
            _ => false,
        };
        if commit_key {
            let Some(review) = self.save_review.as_mut() else {
                return ScreenAction::None;
            };
            if review.armed.on_enter(std::time::Instant::now()) == EnterOutcome::Commit {
                self.save_review = None;
                return self.commit_save();
            }
            return ScreenAction::None;
        }
        if *code == KeyCode::Esc {
            self.save_review = None;
        } else if let Some(review) = self.save_review.as_mut() {
            review.armed.disarm();
        }
        ScreenAction::None
    }

    /// True when the file on disk is not the text this screen loaded or
    /// last saved. Saving over it would drop someone else's edit (#1278).
    fn disk_changed_since_load(&self, path: &std::path::Path) -> bool {
        std::fs::read_to_string(path).ok() != self.loaded_text
    }

    fn github_tab_index() -> usize {
        SettingsTab::ALL
            .iter()
            .position(|t| *t == SettingsTab::GitHub)
            .unwrap_or(0)
    }

    /// The focused row is `github.auto_merge` and it is off.
    fn focused_auto_merge_is_off(&self) -> bool {
        if self.active_tab() != SettingsTab::GitHub {
            return false;
        }
        self.fields_per_tab[Self::github_tab_index()]
            .get(self.field_index)
            .is_some_and(|f| {
                f.widget.label() == "auto_merge"
                    && matches!(&f.widget, WidgetKind::Toggle(t) if !t.value)
            })
    }

    /// Keys while the auto-merge confirm is open: it takes every key. The
    /// value turns on only after the typed word is confirmed.
    fn handle_auto_merge_confirm_key(
        &mut self,
        code: &KeyCode,
        modifiers: &KeyModifiers,
    ) -> ScreenAction {
        let key = KeyEvent::new(*code, *modifiers);
        let Some(confirm) = self.auto_merge_confirm.as_mut() else {
            return ScreenAction::None;
        };
        match confirm.handle_key(key) {
            ConfirmOutcome::Pending => {}
            ConfirmOutcome::Cancelled => self.auto_merge_confirm = None,
            ConfirmOutcome::Confirmed => {
                self.auto_merge_confirm = None;
                let tab = Self::github_tab_index();
                if let Some(field) = self.fields_per_tab[tab]
                    .iter_mut()
                    .find(|f| f.widget.label() == "auto_merge")
                    && let WidgetKind::Toggle(ref mut toggle) = field.widget
                {
                    toggle.value = true;
                }
                self.sync_widgets_to_config();
                self.run_all_validations();
            }
        }
        ScreenAction::None
    }

    /// Writes the config. Success promotes the preview; failure shows the error.
    fn commit_save(&mut self) -> ScreenAction {
        if let Some(path) = self.config_path.clone()
            && self.disk_changed_since_load(&path)
        {
            return self.report_save_error(stale_file_error(&path));
        }
        match self.save_config() {
            Ok(()) => {
                let config = self.config.clone();
                // Promote preview to actual theme on save
                self.live_preview = false;
                ScreenAction::UpdateConfig(Box::new(config))
            }
            Err(e) => self.report_save_error(e),
        }
    }

    fn report_save_error(&mut self, e: anyhow::Error) -> ScreenAction {
        tracing::error!("Settings save failed: {:#}", e);
        let stored: String = format!("{:#}", e).chars().take(512).collect();
        self.save_error_flash = Some((stored.clone(), std::time::Instant::now()));
        ScreenAction::LogActivity {
            tag: "SETTINGS".into(),
            message: format!("Save failed — {}", stored),
            level: crate::tui::activity_log::LogLevel::Error,
        }
    }
}

/// The save is refused because the file changed on disk after it was loaded.
fn stale_file_error(path: &std::path::Path) -> anyhow::Error {
    anyhow::anyhow!(
        "{} changed on disk since it was loaded; reload Settings before saving",
        path.display()
    )
}

impl Screen for SettingsScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        let Event::Key(KeyEvent {
            code,
            modifiers,
            kind: crossterm::event::KeyEventKind::Press,
            ..
        }) = event
        else {
            return ScreenAction::None;
        };

        // The review takes every key, so a focused text field cannot eat Enter (#1278).
        if self.save_review.is_some() {
            return self.handle_save_review_key(code, modifiers);
        }
        if self.auto_merge_confirm.is_some() {
            return self.handle_auto_merge_confirm_key(code, modifiers);
        }

        if self.active_widget_needs_insert() {
            let idx = self.field_index;
            let tab = self.active_tab;
            let key_event = KeyEvent::new(*code, *modifiers);
            if let Some(field) = self.fields_per_tab[tab].get_mut(idx) {
                field.widget.handle_input(key_event);
            }
            self.sync_widgets_to_config();
            self.run_all_validations();
            return ScreenAction::None;
        }

        // Sidebar search input. When active, captures every key event so
        // chars type into the query, Backspace pops, Enter/Esc exit. Esc
        // also clears the query; Enter keeps it so the filter sticks.
        // After every mutation we clamp `active_tab` onto the visible
        // (filtered) set so the selection bar always stays in view.
        if self.sidebar_search_active {
            match *code {
                KeyCode::Esc => {
                    self.sidebar_search.clear();
                    self.sidebar_search_active = false;
                }
                KeyCode::Enter => {
                    self.sidebar_search_active = false;
                }
                KeyCode::Backspace => {
                    self.sidebar_search.pop();
                }
                KeyCode::Char(c) if c.is_ascii() && !c.is_control() => {
                    self.sidebar_search.push(c);
                }
                _ => {}
            }
            self.clamp_active_to_visible();
            return ScreenAction::None;
        }

        // Enter search mode on `/` (vim-style) when no widget is taking
        // text input. `/` typed inside a TextInput sub-field stays a
        // literal because that path returns earlier via
        // active_widget_needs_insert.
        if matches!(*code, KeyCode::Char('/')) && modifiers.is_empty() {
            self.sidebar_search_active = true;
            return ScreenAction::None;
        }

        // Handle discard confirmation
        if self.confirm_discard {
            return match *code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.confirm_discard = false;
                    // Clear preview on discard — the Pop handler will also clear it
                    ScreenAction::Pop
                }
                _ => {
                    self.confirm_discard = false;
                    ScreenAction::None
                }
            };
        }

        match (*code, *modifiers) {
            (KeyCode::Esc, _) => {
                if self.is_dirty() {
                    self.confirm_discard = true;
                    ScreenAction::None
                } else {
                    ScreenAction::Pop
                }
            }
            (KeyCode::Char('s'), KeyModifiers::CONTROL) => {
                if self.has_validation_errors() {
                    let summary = self
                        .validation_error_summary()
                        .unwrap_or_else(|| "validation failed".to_string());
                    self.save_error_flash = Some((summary.clone(), std::time::Instant::now()));
                    return ScreenAction::LogActivity {
                        tag: "SETTINGS".into(),
                        message: format!("Save blocked — {}", summary),
                        level: crate::tui::activity_log::LogLevel::Error,
                    };
                }
                self.open_save_review()
            }
            (KeyCode::Char('r'), KeyModifiers::CONTROL) => {
                self.reset_to_original();
                self.live_preview = false;
                ScreenAction::PreviewTheme(None)
            }
            (KeyCode::Tab, _) => {
                self.next_tab();
                ScreenAction::None
            }
            (KeyCode::BackTab, _) => {
                self.prev_tab();
                ScreenAction::None
            }
            (KeyCode::Up, _) | (KeyCode::Char('k'), KeyModifiers::NONE) => {
                if self.active_tab() == SettingsTab::Flags {
                    self.flags_selected = self.flags_selected.saturating_sub(1);
                } else {
                    // Delegate first so DynamicMap/DynamicRows can walk
                    // back through their internal focus state. Only when
                    // the widget reports it is at the top boundary
                    // (return value `false`) does the outer cursor climb
                    // up to the previous field — that's how Up can return
                    // to the Default-provider dropdown above the agents
                    // DynamicMap instead of skipping entry fields.
                    let idx = self.field_index;
                    let tab = self.active_tab;
                    let inner_consumed = self.fields_per_tab[tab]
                        .get_mut(idx)
                        .map(|f| f.widget.try_focus_prev())
                        .unwrap_or(false);
                    if !inner_consumed && self.field_index > 0 {
                        self.field_index -= 1;
                    }
                }
                ScreenAction::None
            }
            (KeyCode::Down, _) | (KeyCode::Char('j'), KeyModifiers::NONE) => {
                if self.active_tab() == SettingsTab::Flags {
                    let max = crate::flags::Flag::all().len().saturating_sub(1);
                    if self.flags_selected < max {
                        self.flags_selected += 1;
                    }
                } else {
                    let idx = self.field_index;
                    let tab = self.active_tab;
                    let inner_consumed = self.fields_per_tab[tab]
                        .get_mut(idx)
                        .map(|f| f.widget.try_focus_next())
                        .unwrap_or(false);
                    if !inner_consumed
                        && self.field_count() > 0
                        && self.field_index + 1 < self.field_count()
                    {
                        self.field_index += 1;
                    }
                }
                ScreenAction::None
            }
            _ => {
                // Flags tab is read-only — skip widget delegation
                if self.active_tab() == SettingsTab::Flags {
                    return ScreenAction::None;
                }
                // Tab-level shortcuts for dynamic-cardinality widgets.
                // `a` add, `d` delete, `u` undo route to the FIRST
                // DynamicMap / DynamicRows widget on the active tab,
                // regardless of which scalar field currently owns the
                // cursor. Without this, pressing `a` while focused on
                // `max_concurrent` (a NumberStepper, no `a` handler)
                // would silently do nothing even though the tab also
                // hosts `completion_gates.commands` with a visible
                // "[a] add first row" hint.
                if matches!(
                    *code,
                    KeyCode::Char('a') | KeyCode::Char('d') | KeyCode::Char('u')
                ) && modifiers.is_empty()
                {
                    let idx = self.field_index;
                    let tab = self.active_tab;
                    let key_event = KeyEvent::new(*code, *modifiers);
                    // Don't double-handle if the current field is itself
                    // a dynamic widget — fall through to the normal
                    // delegation arm below so its own state machine sees
                    // the key exactly once.
                    let current_is_dynamic = self.fields_per_tab[tab]
                        .get(idx)
                        .map(|f| {
                            matches!(
                                f.widget,
                                crate::tui::widgets::WidgetKind::DynamicMap(_)
                                    | crate::tui::widgets::WidgetKind::DynamicRows(_)
                            )
                        })
                        .unwrap_or(false);
                    if !current_is_dynamic
                        && let Some(target_idx) = self.fields_per_tab[tab].iter().position(|f| {
                            matches!(
                                f.widget,
                                crate::tui::widgets::WidgetKind::DynamicMap(_)
                                    | crate::tui::widgets::WidgetKind::DynamicRows(_)
                            )
                        })
                    {
                        self.field_index = target_idx;
                        if let Some(field) = self.fields_per_tab[tab].get_mut(target_idx) {
                            field.widget.handle_input(key_event);
                        }
                        return ScreenAction::None;
                    }
                }
                // Special-case Project action rows: Enter/Space triggers
                // file operations rather than the toggle's normal behaviour.
                if self.active_tab() == SettingsTab::Project
                    && matches!(*code, KeyCode::Enter | KeyCode::Char(' '))
                {
                    let label = self
                        .current_fields()
                        .get(self.field_index)
                        .map(|f| f.widget.label())
                        .unwrap_or("");
                    if label.starts_with("Reset Settings") {
                        return ScreenAction::ResetSettingsFromDetection;
                    }
                    if label.starts_with("Normalize Agent Config") {
                        return ScreenAction::NormalizeAgentConfig;
                    }
                }
                // Turning `github.auto_merge` on waits for the typed confirm (#1278).
                if self.focused_auto_merge_is_off()
                    && modifiers.is_empty()
                    && matches!(code, KeyCode::Char(' ') | KeyCode::Enter)
                {
                    self.auto_merge_confirm = Some(TypedConfirm::new(
                        "Turn on auto-merge?",
                        "CONFIRM",
                        "turn on",
                        vec![(
                            String::new(),
                            "PRs merge without a human once their checks pass.".to_string(),
                        )],
                    ));
                    return ScreenAction::None;
                }
                // Delegate to active widget for non-navigation keys
                let idx = self.field_index;
                let tab = self.active_tab;
                let key_event = KeyEvent::new(*code, *modifiers);
                let changed = self.fields_per_tab[tab]
                    .get_mut(idx)
                    .map(|f| f.widget.handle_input(key_event))
                    == Some(WidgetAction::Changed);
                if changed {
                    self.sync_widgets_to_config();
                    self.run_all_validations();
                    if self.live_preview {
                        return ScreenAction::PreviewTheme(Some(self.config.tui.theme.clone()));
                    }
                }
                ScreenAction::None
            }
        }
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_screen(f, area, theme);
    }

    fn footer_hints(&self) -> Vec<(&'static str, &'static str)> {
        self.footer_hints_impl()
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        if self.active_widget_needs_insert() {
            Some(InputMode::Insert)
        } else {
            Some(InputMode::Normal)
        }
    }
}
