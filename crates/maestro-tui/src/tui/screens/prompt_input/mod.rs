mod draw;
#[cfg(test)]
mod tests;
mod types;

pub use types::{
    ClipboardContent, ClipboardProvider, ClipboardText, IssueLink, PromptInputScreen, SettingsRow,
    SystemClipboard,
};

use super::{PromptSessionConfig, Screen, ScreenAction};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::theme::Theme;
use crate::tui::widgets::launch_dialog::{LaunchAction, LaunchDialog, PromptFlavour};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{Frame, layout::Rect};

impl KeymapProvider for PromptInputScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        vec![
            key_group(
                "Prompt Editor",
                &[
                    ("Ctrl+s", "Review & run (launch dialog)"),
                    ("Enter", "New line"),
                    ("Ctrl+j", "New line"),
                    ("Ctrl+z", "Undo"),
                    ("Ctrl+v", "Paste from clipboard"),
                    ("Tab", "Next: editor → Run settings → images"),
                    ("Up/Down", "Browse prompt history"),
                    ("Esc", "Back"),
                ],
            ),
            key_group(
                "Image List",
                &[
                    ("a", "Add image path"),
                    ("d", "Delete selected image"),
                    ("j/k", "Navigate images"),
                ],
            ),
            key_group(
                "Run settings",
                // ↑/↓ pick the row here; Help lists them once, as history.
                &[("Left/Right/Space", "Change Issue or Mode (Up/Down pick)")],
            ),
        ]
    }
}

fn key_group(title: &'static str, bindings: &[(&'static str, &'static str)]) -> KeyBindingGroup {
    KeyBindingGroup {
        title,
        bindings: bindings
            .iter()
            .map(|(key, description)| KeyBinding { key, description })
            .collect(),
    }
}

/// A bare Enter: the multi-line `Input` turns it into a newline.
fn bare_enter() -> Event {
    Event::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
}

impl PromptInputScreen {
    const STATUS_EMPTY: &'static str = "Type a prompt first";

    /// `⌃S` (#1271): open the shared launch dialog, prompt flavour. An empty
    /// prompt opens nothing; the status line says why.
    fn open_launch_dialog(&mut self) {
        let text = self.editor_text();
        if text.trim().is_empty() {
            self.status_message = Some(Self::STATUS_EMPTY.to_string());
            self.focus_ring.set(Self::PROMPT_EDITOR_PANE);
            return;
        }
        let mut dialog = LaunchDialog::for_prompt(
            &text,
            self.mode,
            PromptFlavour {
                what: self.link_words(),
                branch: self.launch_branch(),
            },
        );
        dialog.set_budget(self.launch_budget.clone());
        self.launch_dialog = Some(dialog);
    }

    /// Keys while the dialog is open: it owns them all.
    fn handle_dialog(&mut self, event: &Event) -> ScreenAction {
        let Some(dialog) = self.launch_dialog.as_mut() else {
            return ScreenAction::None;
        };
        match dialog.handle_input(event) {
            LaunchAction::Cancel => {
                self.launch_dialog = None;
                ScreenAction::None
            }
            LaunchAction::Confirm(_) => {
                self.mode = dialog.mode;
                self.launch_dialog = None;
                self.submit()
            }
            LaunchAction::OpenBudgetFix => ScreenAction::OpenBudgetSettings,
            LaunchAction::None => ScreenAction::None,
        }
    }

    /// Keys on the Run settings stop: `↑/↓` pick a row, `←/→`/Space change
    /// it. `⏎` does nothing here (#1271).
    fn handle_settings(&mut self, code: KeyCode) {
        let forward = match code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.settings_row = SettingsRow::Issue;
                return;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.settings_row = SettingsRow::Mode;
                return;
            }
            KeyCode::Right | KeyCode::Char(' ') => true,
            KeyCode::Left => false,
            _ => return,
        };
        match self.settings_row {
            SettingsRow::Mode => self.mode = self.mode.step(forward),
            SettingsRow::Issue if self.detected_issue_numbers.len() >= 2 => {
                self.link = match self.link {
                    IssueLink::MentionOnly => IssueLink::OnePr,
                    IssueLink::OnePr => IssueLink::MentionOnly,
                };
            }
            SettingsRow::Issue => {}
        }
    }

    /// The Issue row in words, shared by the strip and the dialog.
    pub(crate) fn link_words(&self) -> String {
        match (self.detected_issue_numbers.len(), self.link) {
            (0, _) => "no issue linked".to_string(),
            (_, IssueLink::OnePr) => self.one_pr_words(),
            _ => format!("mentions {} (text only)", self.refs_words()),
        }
    }

    /// `one PR closes #1 #2`: the `OnePr` choice, also drawn when unpicked.
    pub(crate) fn one_pr_words(&self) -> String {
        format!("one PR closes {}", self.refs_words())
    }

    fn refs_words(&self) -> String {
        let refs: Vec<String> = self
            .detected_issue_numbers
            .iter()
            .map(|n| format!("#{n}"))
            .collect();
        refs.join(" ")
    }

    /// Build the launch action from the current editor + settings.
    /// Returns `ScreenAction::None` when the prompt is empty.
    fn submit(&self) -> ScreenAction {
        let text = self.editor_text();
        if text.trim().is_empty() {
            return ScreenAction::None;
        }
        let (produce_pr, interaction) = self.mode.flags();
        if self.link == IssueLink::OnePr && self.detected_issue_numbers.len() >= 2 {
            let issues: Vec<(u64, String)> = self
                .detected_issue_numbers
                .iter()
                .map(|n| (*n, format!("Issue #{}", n)))
                .collect();
            return ScreenAction::LaunchUnifiedSession(super::UnifiedSessionConfig {
                issues,
                custom_prompt: Some(text),
                agent_id: None,
                produce_pr,
                interaction,
                image_paths: self.image_paths.clone(),
            });
        }
        ScreenAction::LaunchPromptSession(PromptSessionConfig {
            prompt: text,
            image_paths: self.image_paths.clone(),
            agent_id: None,
            produce_pr,
            interaction,
        })
    }
}

impl Screen for PromptInputScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        if self.launch_dialog.is_some() {
            return self.handle_dialog(event);
        }
        if let Event::Paste(text) = event {
            self.paste_text(text);
            return ScreenAction::None;
        }

        if let Event::Key(KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            if *modifiers == KeyModifiers::CONTROL && *code == KeyCode::Char('v') {
                self.paste_from_clipboard();
                return ScreenAction::None;
            }

            if *modifiers == KeyModifiers::CONTROL && *code == KeyCode::Char('s') {
                self.open_launch_dialog();
                return ScreenAction::None;
            }

            if *code == KeyCode::Esc {
                if self.editing_image_path {
                    self.editing_image_path = false;
                    self.image_path_input.clear();
                    return ScreenAction::None;
                }
                return ScreenAction::Pop;
            }

            if *code == KeyCode::Tab {
                self.focus_ring.next();
                return ScreenAction::None;
            }
            if *code == KeyCode::BackTab {
                self.focus_ring.previous();
                return ScreenAction::None;
            }

            if self.is_settings_focused() {
                self.handle_settings(*code);
                return ScreenAction::None;
            }

            // Route input based on focus and editing state
            if self.editing_image_path {
                match code {
                    KeyCode::Enter => {
                        let candidate = self.image_path_input.trim();
                        if candidate.is_empty() {
                            // Empty = cancel the add.
                            self.editing_image_path = false;
                            self.image_path_input.clear();
                            self.image_path_error = None;
                        } else if std::path::Path::new(candidate).is_file() {
                            self.image_paths.push(candidate.to_string());
                            self.editing_image_path = false;
                            self.image_path_input.clear();
                            self.image_path_error = None;
                        } else {
                            // Poka-yoke (#1023): reject a path with no existing
                            // file behind it. Stay in edit mode so the user can
                            // fix the typo instead of failing silently at launch.
                            self.image_path_error = Some(format!("No file at: {candidate}"));
                        }
                    }
                    KeyCode::Backspace => {
                        self.image_path_input.pop();
                        self.image_path_error = None;
                    }
                    KeyCode::Char(c) => {
                        self.image_path_input.push(*c);
                        self.image_path_error = None;
                    }
                    _ => {}
                }
                return ScreenAction::None;
            }

            if self.is_prompt_editor_focused() {
                match (code, modifiers) {
                    // ⏎ (any modifier) and the Ctrl+J alias insert a newline;
                    // only ⌃S leads to a launch (#1271).
                    (KeyCode::Char('j'), m) if m.contains(KeyModifiers::CONTROL) => {
                        self.editor.input(bare_enter());
                    }
                    (KeyCode::Enter, _) => {
                        self.editor.input(bare_enter());
                    }
                    // ⌃Z undo (§02.10): the editor's undo key is ⌃U.
                    (KeyCode::Char('z'), m) if *m == KeyModifiers::CONTROL => {
                        self.editor.input(Event::Key(KeyEvent::new(
                            KeyCode::Char('u'),
                            KeyModifiers::CONTROL,
                        )));
                        self.refresh_detected_refs();
                    }
                    // Up → history navigation when cursor is on first line
                    (KeyCode::Up, _) => {
                        let cursor_row = self.editor.cursor().0;
                        if cursor_row == 0 {
                            // On first line — navigate history
                            if !self.history.is_empty() && self.history_cursor.is_none() {
                                self.draft_prompt = self.editor_text();
                                let idx = self.history.len() - 1;
                                self.history_cursor = Some(idx);
                                self.set_editor_text(&self.history[idx].clone());
                            } else if let Some(idx) = self.history_cursor
                                && idx > 0
                            {
                                self.history_cursor = Some(idx - 1);
                                self.set_editor_text(&self.history[idx - 1].clone());
                            }
                        } else {
                            // Multi-line: move cursor up
                            self.editor.input(event.clone());
                        }
                    }
                    // Down → history navigation when cursor is on last line
                    (KeyCode::Down, _) => {
                        let cursor_row = self.editor.cursor().0;
                        let last_row = self.editor.lines().len().saturating_sub(1);
                        if cursor_row == last_row {
                            // On last line — navigate history
                            if let Some(idx) = self.history_cursor {
                                if idx + 1 < self.history.len() {
                                    self.history_cursor = Some(idx + 1);
                                    self.set_editor_text(&self.history[idx + 1].clone());
                                } else {
                                    self.history_cursor = None;
                                    let draft = self.draft_prompt.clone();
                                    self.set_editor_text(&draft);
                                }
                            }
                        } else {
                            // Multi-line: move cursor down
                            self.editor.input(event.clone());
                        }
                    }
                    // All other keys → delegate to the Input
                    _ => {
                        self.editor.input(event.clone());
                        self.history_cursor = None;
                        self.refresh_detected_refs();
                    }
                }
            } else if self.is_image_list_focused() {
                match code {
                    KeyCode::Char('a') => {
                        self.editing_image_path = true;
                        self.image_path_input.clear();
                    }
                    KeyCode::Char('d') if !self.image_paths.is_empty() => {
                        self.image_paths.remove(self.selected_image);
                        if self.selected_image > 0 && self.selected_image >= self.image_paths.len()
                        {
                            self.selected_image = self.image_paths.len().saturating_sub(1);
                        }
                    }
                    KeyCode::Char('j') | KeyCode::Down
                        if !self.image_paths.is_empty()
                            && self.selected_image < self.image_paths.len() - 1 =>
                    {
                        self.selected_image += 1;
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        self.selected_image = self.selected_image.saturating_sub(1);
                    }
                    _ => {}
                }
            }
        }
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_impl(f, area, theme);
    }

    fn footer_hints(&self) -> Vec<(&'static str, &'static str)> {
        self.footer_hints_impl()
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        if self.is_prompt_editor_focused() && self.launch_dialog.is_none() {
            Some(InputMode::Insert)
        } else {
            Some(InputMode::Normal)
        }
    }
}
