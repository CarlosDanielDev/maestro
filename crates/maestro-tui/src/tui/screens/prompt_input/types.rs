use crate::tui::navigation::focus::{FocusId, FocusRing};
use crate::tui::widgets::input::highlight::HighlightSet;
use crate::tui::widgets::input::{Input, InputConfig};
use crate::tui::widgets::launch_dialog::{LaunchBudget, LaunchDialog, LaunchMode};
use crossterm::event::Event;
use std::path::PathBuf;

/// Result of reading the system clipboard.
pub enum ClipboardContent {
    /// Clipboard contained image data, saved to a temp file at this path.
    Image(PathBuf),
    /// Clipboard contained text (possibly a file path).
    Text(String),
    /// Clipboard was empty or unreadable.
    Empty,
    /// Clipboard backend failed to initialise (e.g. no display on WSL).
    Unavailable,
}

/// Result of a text-only clipboard read (#1663).
pub enum ClipboardText {
    Text(String),
    /// The clipboard holds an image; nothing was saved.
    Image,
    /// Empty, unreadable, or no backend.
    Nothing,
}

/// Trait for clipboard access, enabling test mocking.
pub trait ClipboardProvider: Send {
    fn read(&self) -> ClipboardContent;

    /// Text-only read for a text field (#1663). The default maps `read`;
    /// an adapter whose `read` saves images must override it so an image
    /// is reported, never written to disk.
    fn read_text(&self) -> ClipboardText {
        match self.read() {
            ClipboardContent::Text(text) => ClipboardText::Text(text),
            ClipboardContent::Image(_) => ClipboardText::Image,
            ClipboardContent::Empty | ClipboardContent::Unavailable => ClipboardText::Nothing,
        }
    }
}

/// Production clipboard using arboard.
///
/// Wraps clipboard access in `catch_unwind` because `arboard::Clipboard::new()`
/// can panic on WSL environments without a display server (X11/Wayland).
pub struct SystemClipboard;

impl ClipboardProvider for SystemClipboard {
    fn read(&self) -> ClipboardContent {
        if !crate::tui::clipboard::backend_available() {
            return ClipboardContent::Unavailable;
        }

        let mut clipboard = match arboard::Clipboard::new() {
            Ok(c) => c,
            Err(_) => return ClipboardContent::Unavailable,
        };

        // Try image first
        if let Ok(image) = clipboard.get_image()
            && let Some(path) = save_clipboard_image(&image)
        {
            return ClipboardContent::Image(path);
        }

        // Fall back to text
        if let Ok(text) = clipboard.get_text()
            && !text.trim().is_empty()
        {
            return ClipboardContent::Text(text.trim().to_string());
        }

        ClipboardContent::Empty
    }

    /// Text first, then only a check for an image: nothing is saved (#1663).
    fn read_text(&self) -> ClipboardText {
        if !crate::tui::clipboard::backend_available() {
            return ClipboardText::Nothing;
        }
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return ClipboardText::Nothing;
        };
        if let Ok(text) = clipboard.get_text()
            && !text.trim().is_empty()
        {
            return ClipboardText::Text(text.trim().to_string());
        }
        if clipboard.get_image().is_ok() {
            return ClipboardText::Image;
        }
        ClipboardText::Nothing
    }
}

/// Save arboard image data to a temp PNG file.
fn save_clipboard_image(img: &arboard::ImageData) -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("maestro-clips");
    std::fs::create_dir_all(&dir).ok()?;
    let filename = format!("clip-{}.png", uuid::Uuid::new_v4());
    let path = dir.join(&filename);

    let rgba_buf: image::RgbaImage =
        image::ImageBuffer::from_raw(img.width as u32, img.height as u32, img.bytes.to_vec())?;
    rgba_buf.save(&path).ok()?;

    Some(path)
}

/// How the issues the prompt names (`#n`) take part in the launch (#1271).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IssueLink {
    /// The refs stay plain text in a prompt session.
    #[default]
    MentionOnly,
    /// Two or more refs: one unified session whose PR closes them all.
    OnePr,
}

/// The Run settings row the strip's `▌` marks; `←/→` changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsRow {
    #[default]
    Issue,
    Mode,
}

pub struct PromptInputScreen {
    pub(crate) editor: Input,
    pub(crate) image_paths: Vec<String>,
    pub(crate) focus_ring: FocusRing,
    pub(crate) image_path_input: String,
    pub(crate) editing_image_path: bool,
    /// Poka-yoke (#1023): inline error when the typed image path is not an
    /// existing file. Cleared on edit or a successful add.
    pub(crate) image_path_error: Option<String>,
    pub(crate) selected_image: usize,
    pub(crate) clipboard: Box<dyn ClipboardProvider>,
    /// Transient status message shown after clipboard paste.
    pub(crate) status_message: Option<String>,
    /// Snapshot of prompt history strings, most recent last.
    pub(crate) history: Vec<String>,
    /// Current position in history. None = user is typing a new prompt.
    pub(crate) history_cursor: Option<usize>,
    /// Stashed user input when browsing history.
    pub(crate) draft_prompt: String,
    /// How the `#n` refs launch (#1271). `OnePr` needs two or more.
    pub(crate) link: IssueLink,
    /// Detected issue numbers from the current editor text (cached).
    pub(crate) detected_issue_numbers: Vec<u64>,
    /// How the session runs (#1271). Defaults from `[behavior.launch]`.
    pub(crate) mode: LaunchMode,
    pub(crate) settings_row: SettingsRow,
    /// The shared launch dialog, prompt flavour; `⌃S` opens it.
    pub(crate) launch_dialog: Option<LaunchDialog>,
    /// Fed each frame from `budget_prespawn::launch_budget`.
    pub(crate) launch_budget: LaunchBudget,
    /// The agent the launch uses, for the Run settings strip.
    pub(crate) agent: String,
}

impl PromptInputScreen {
    /// Get the current editor text as a single string.
    pub fn editor_text(&self) -> String {
        self.editor.text()
    }

    /// Backward-compatible accessor for tests and external code.
    #[cfg(test)]
    pub fn prompt_text(&self) -> String {
        self.editor_text()
    }

    /// Returns a display string like "2/3" when browsing history, or None otherwise.
    pub(crate) fn history_indicator(&self) -> Option<String> {
        let cursor = self.history_cursor?;
        let total = self.history.len();
        let position = cursor + 1;
        Some(format!("{}/{}", position, total))
    }

    /// Replace editor content with new text, cursor at end.
    pub fn set_editor_text(&mut self, text: &str) {
        self.editor.set_text(text);
    }
}

impl PromptInputScreen {
    pub fn new() -> Self {
        Self::with_clipboard(Box::new(SystemClipboard))
    }

    pub const PROMPT_EDITOR_PANE: FocusId = FocusId("prompt:editor");
    pub const IMAGE_LIST_PANE: FocusId = FocusId("prompt:images");
    pub const SETTINGS_PANE: FocusId = FocusId("prompt:settings");

    pub fn with_clipboard(clipboard: Box<dyn ClipboardProvider>) -> Self {
        // Clipboard off: Ctrl+V stays with the screen (`paste_from_clipboard`)
        // because the Input's own paste drops images.
        let editor = Input::multi_line(
            InputConfig::new()
                .placeholder("Type your prompt here...")
                .highlight(HighlightSet::ALL),
        );
        Self {
            editor,
            image_paths: Vec::new(),
            focus_ring: FocusRing::new(vec![
                Self::PROMPT_EDITOR_PANE,
                // §02.10: Composer → Run settings → Attachments (#1271).
                Self::SETTINGS_PANE,
                Self::IMAGE_LIST_PANE,
            ]),
            image_path_input: String::new(),
            editing_image_path: false,
            image_path_error: None,
            selected_image: 0,
            clipboard,
            status_message: None,
            history: Vec::new(),
            history_cursor: None,
            draft_prompt: String::new(),
            link: IssueLink::MentionOnly,
            detected_issue_numbers: Vec::new(),
            mode: LaunchMode::Autonomous,
            settings_row: SettingsRow::Issue,
            launch_dialog: None,
            launch_budget: LaunchBudget::default(),
            agent: String::new(),
        }
    }

    /// Seed the mode from `[behavior.launch]` (`default_produce_pr`,
    /// `default_interaction`) — same source as the issue launch dialog.
    pub fn with_launch_defaults(mut self, defaults: (bool, bool)) -> Self {
        self.mode = LaunchMode::from_defaults(defaults);
        self
    }

    /// What the Run settings strip and the dialog state, read from App each
    /// frame: the budget (model included) and the agent id.
    pub fn set_run_context(&mut self, budget: LaunchBudget, agent: String) {
        if let Some(dialog) = self.launch_dialog.as_mut() {
            dialog.set_budget(budget.clone());
        }
        self.launch_budget = budget;
        self.agent = agent;
    }

    /// Inject prompt history from the App.
    pub fn set_history(&mut self, prompts: Vec<String>) {
        self.history = prompts;
        self.history_cursor = None;
        self.draft_prompt.clear();
    }

    /// Refresh detected issue references from the current editor text.
    pub(crate) fn refresh_detected_refs(&mut self) {
        let text = self.editor_text();
        self.detected_issue_numbers = crate::tui::issue_refs::extract_issue_numbers(&text);
        // One PR needs two or more distinct refs.
        if self.detected_issue_numbers.len() < 2 {
            self.link = IssueLink::MentionOnly;
        }
    }

    pub(crate) fn is_prompt_editor_focused(&self) -> bool {
        self.focus_ring.is_focused(Self::PROMPT_EDITOR_PANE)
    }

    pub(crate) fn is_image_list_focused(&self) -> bool {
        self.focus_ring.is_focused(Self::IMAGE_LIST_PANE)
    }

    pub(crate) fn is_settings_focused(&self) -> bool {
        self.focus_ring.is_focused(Self::SETTINGS_PANE)
    }

    /// The branch the launch will use: a unified one for `OnePr`, else the
    /// `session-…` slug `session_slug` gives a prompt session at spawn.
    pub(crate) fn launch_branch(&self) -> String {
        if self.link == IssueLink::OnePr {
            crate::provider::github::pr::unified_branch_name(&self.detected_issue_numbers)
        } else {
            "maestro/session-…".to_string()
        }
    }

    pub(crate) fn paste_from_clipboard(&mut self) {
        match self.clipboard.read() {
            ClipboardContent::Image(path) => {
                let path_str = path.to_string_lossy().to_string();
                self.status_message = Some(format!("Pasted image: {}", path_str));
                self.image_paths.push(path_str);
            }
            ClipboardContent::Text(text) => {
                self.paste_text(&text);
            }
            ClipboardContent::Empty => {
                self.status_message = Some("Clipboard is empty".to_string());
            }
            ClipboardContent::Unavailable => {
                self.status_message = Some("Clipboard not available on this platform".to_string());
            }
        }
    }

    /// Insert a pasted payload into the active text target.
    ///
    /// Insertion is atomic: embedded newlines stay as newline characters
    /// and never become `KeyCode::Enter` submit events. Shared by the
    /// `Ctrl+V` clipboard path and the bracketed-paste event arm.
    ///
    /// The editor path is cleaned by the `Input` itself (ANSI sequences
    /// stripped whole, then the shared paste sanitizer; `\n` and `\t`
    /// kept). An image path drops every control char.
    pub fn paste_text(&mut self, text: &str) {
        if self.is_prompt_editor_focused() {
            if self.editor.input(Event::Paste(text.to_string())) {
                self.status_message = Some(Self::STATUS_PASTED_TEXT.to_string());
                self.history_cursor = None;
                self.refresh_detected_refs();
            }
        } else if self.is_image_list_focused() {
            let sanitized = Self::sanitize_path(text);
            if sanitized.is_empty() {
                return;
            }
            self.status_message = Some(format!("Pasted path: {}", sanitized));
            self.image_paths.push(sanitized);
        }
    }

    const STATUS_PASTED_TEXT: &'static str = "Pasted text into prompt";

    fn sanitize_path(text: &str) -> String {
        text.chars()
            .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
            .collect()
    }
}

impl Default for PromptInputScreen {
    fn default() -> Self {
        Self::new()
    }
}
