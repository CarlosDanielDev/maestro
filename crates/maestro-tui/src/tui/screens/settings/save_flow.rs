//! The Ctrl+S save flow: the review, the armed save, the disk-change guard,
//! and the typed confirm for `github.auto_merge` (#1278).

use anyhow::Context;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{SettingsScreen, SettingsTab};
use crate::tui::ds::confirm::ConfirmOutcome;
use crate::tui::screens::ScreenAction;
use crate::tui::widgets::WidgetKind;

impl SettingsScreen {
    /// The Ctrl+S review is open (the save has not written yet).
    pub(crate) fn save_review_open(&self) -> bool {
        self.save_review.is_some()
    }

    /// The typed confirm for `github.auto_merge` is open.
    pub(crate) fn auto_merge_confirm_open(&self) -> bool {
        self.auto_merge_confirm.is_some()
    }

    /// Ctrl+S: open the review of what the save would write. Without a
    /// config path there is no file to review, so the save runs and fails
    /// as before.
    pub(super) fn open_save_review(&mut self) -> ScreenAction {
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
    pub(super) fn review_diff(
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
    pub(super) fn handle_save_review_key(
        &mut self,
        code: &KeyCode,
        modifiers: &KeyModifiers,
    ) -> ScreenAction {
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
    pub(super) fn disk_changed_since_load(&self, path: &std::path::Path) -> bool {
        std::fs::read_to_string(path).ok() != self.loaded_text
    }

    pub(super) fn github_tab_index() -> usize {
        SettingsTab::ALL
            .iter()
            .position(|t| *t == SettingsTab::GitHub)
            .unwrap_or(0)
    }

    /// The focused row is `github.auto_merge` and it is off.
    pub(super) fn focused_auto_merge_is_off(&self) -> bool {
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
    pub(super) fn handle_auto_merge_confirm_key(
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
    pub(super) fn commit_save(&mut self) -> ScreenAction {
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

    pub(super) fn report_save_error(&mut self, e: anyhow::Error) -> ScreenAction {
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
