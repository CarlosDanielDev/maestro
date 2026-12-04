//! Clipboard glue for the canonical `Input` widget (#966).
//!
//! No new backend: the read side is `screens::prompt_input::ClipboardProvider`
//! and the write side is `tui::clipboard::Clipboard`, both wrapping `arboard`
//! with a `catch_unwind` + `backend_available()` guard. A missing backend
//! (headless, WSL without a display) reads as `Unavailable` / a write error,
//! and both are a silent no-op here.

use super::Input;
use crate::tui::clipboard::{self, Clipboard};
use crate::tui::screens::prompt_input::{self, ClipboardProvider, ClipboardText};
use crate::tui::screens::wizard_fields::{collapse_newlines_to_space, sanitize_paste};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Shown on a text-only `Input` when ⌃V finds an image (#1663).
pub(crate) const IMAGE_PASTE_NOTICE: &str = "image paste not supported here";

/// The clipboard pair an `Input` uses for Ctrl+V / Ctrl+C.
pub(crate) struct InputClipboard {
    reader: Box<dyn ClipboardProvider>,
    writer: Box<dyn Clipboard>,
}

impl InputClipboard {
    /// The real system clipboard. Building it touches nothing; `arboard` is
    /// only opened on the first Ctrl+V / Ctrl+C.
    pub(crate) fn system() -> Self {
        Self::new(
            Box::new(prompt_input::SystemClipboard),
            Box::new(clipboard::SystemClipboard),
        )
    }

    pub(crate) fn new(reader: Box<dyn ClipboardProvider>, writer: Box<dyn Clipboard>) -> Self {
        Self { reader, writer }
    }

    /// Text-only read (#1663): an image is reported, never saved to disk.
    pub(crate) fn read_text(&self) -> ClipboardText {
        self.reader.read_text()
    }

    /// Put `text` on the clipboard. Empty text is skipped so a stray Ctrl+C
    /// on an empty field never wipes the clipboard. A failed write (no
    /// backend) is ignored: the input has no status line to report it on.
    pub(crate) fn write(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let _ = self.writer.write(text);
    }
}

impl Input {
    /// Whether this field uses the clipboard ([`super::InputConfig::clipboard`]).
    pub fn clipboard_on(&self) -> bool {
        self.clipboard_on
    }

    /// A one-key notice to show under the field, e.g. after ⌃V found an image.
    pub fn notice(&self) -> Option<&str> {
        self.notice
    }

    /// The ⌃K palette's `copy input` (#1648): put the whole buffer on the
    /// clipboard through the writer. `Ok(chars copied)`; `Err` when there
    /// is no backend. An empty buffer copies nothing (`Ok(0)`), so the
    /// clipboard is never wiped.
    pub(crate) fn copy_all(&self) -> anyhow::Result<usize> {
        let text = self.text();
        if text.is_empty() {
            return Ok(0);
        }
        self.clipboard.writer.write(&text)?;
        Ok(text.chars().count())
    }
}

/// Clean pasted text (bracketed paste or Ctrl+V) before it reaches the
/// buffer: strip ANSI escape sequences whole (`\x1b[31mred` -> `red`), then
/// the shared wizard paste sanitizer. `strip_ansi` also drops TAB and CR, so
/// single-line newlines collapse first (a bare CR still becomes a space) and
/// tabs are kept by stripping each tab-separated piece on its own.
pub(crate) fn clean_paste(text: &str, single_line: bool) -> String {
    let collapsed = if single_line {
        collapse_newlines_to_space(text)
    } else {
        text.to_string()
    };
    let stripped: Vec<String> = collapsed.split('\t').map(clipboard::strip_ansi).collect();
    sanitize_paste(&stripped.join("\t"), single_line)
}

/// Ctrl+V, exactly — no Shift/Alt.
pub(crate) fn is_paste_key(key: &KeyEvent) -> bool {
    key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('v')
}

/// Ctrl+C, exactly — no Shift/Alt.
pub(crate) fn is_copy_key(key: &KeyEvent) -> bool {
    key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('c')
}

#[cfg(test)]
mod tests {
    use super::super::{Input, InputConfig};
    use super::*;
    use crate::tui::clipboard::testing::MockClipboard;
    use crate::tui::screens::prompt_input::ClipboardContent;
    use crossterm::event::Event;

    /// Read-side fake: returns a fixed content on every read.
    struct FakeReader(fn() -> ClipboardContent);

    impl ClipboardProvider for FakeReader {
        fn read(&self) -> ClipboardContent {
            (self.0)()
        }
    }

    fn text_reader() -> Box<dyn ClipboardProvider> {
        Box::new(FakeReader(|| {
            ClipboardContent::Text("from\nclip\x07board".to_string())
        }))
    }

    fn ctrl(c: char) -> Event {
        Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL))
    }

    fn with_fakes(cfg: InputConfig, single_line: bool, writer: &MockClipboard) -> Input {
        let mut input = if single_line {
            Input::single_line(cfg)
        } else {
            Input::multi_line(cfg)
        };
        input.set_clipboard(InputClipboard::new(text_reader(), Box::new(writer.clone())));
        input
    }

    #[test]
    fn input_clipboard_off_ignores_paste() {
        let writer = MockClipboard::new();
        let mut input = with_fakes(InputConfig::new().initial("keep"), true, &writer);
        assert!(!input.input(ctrl('v')), "Ctrl+V must not change the input");
        assert!(!input.input(ctrl('c')), "Ctrl+C must not change the input");
        assert_eq!(input.text(), "keep");
        assert_eq!(writer.write_count(), 0, "Ctrl+C must not copy when off");
    }

    #[test]
    fn input_paste_sanitized_single_line_collapses() {
        let mut input = Input::single_line(InputConfig::new());
        let changed = input.input(Event::Paste(
            "a\x1b[31mb\u{202E}c\r\nd\x00e\u{FEFF}f".to_string(),
        ));
        assert!(changed);
        // ANSI sequence stripped whole; bidi override, NUL and BOM dropped;
        // CRLF collapses to one space.
        assert_eq!(input.text(), "abc def");
        assert_eq!(input.lines().len(), 1);
    }

    #[test]
    fn input_paste_sanitized_multi_line_keeps_newlines() {
        let mut input = Input::multi_line(InputConfig::new());
        input.input(Event::Paste("a\x07b\nc".to_string()));
        assert_eq!(input.text(), "ab\nc");
    }

    #[test]
    fn input_paste_strips_ansi_and_keeps_tabs_multi_line() {
        let mut input = Input::multi_line(InputConfig::new());
        input.input(Event::Paste("\x1b[31mred\x1b[0m\tx\ny".to_string()));
        assert_eq!(input.text(), "red\tx\ny");
    }

    #[test]
    fn input_paste_single_line_bare_cr_becomes_space() {
        let mut input = Input::single_line(InputConfig::new());
        input.input(Event::Paste("a\rb".to_string()));
        assert_eq!(input.text(), "a b");
    }

    #[test]
    fn input_ctrl_v_ctrl_c_use_clipboard() {
        let writer = MockClipboard::new();
        let mut input = with_fakes(InputConfig::new().clipboard(true), true, &writer);
        assert!(input.input(ctrl('v')));
        // Same sanitizer as bracketed paste: BEL dropped, newline collapsed.
        assert_eq!(input.text(), "from clipboard");
        assert!(!input.input(ctrl('c')), "copy does not change the input");
        assert_eq!(writer.recorded_writes(), vec!["from clipboard".to_string()]);
    }

    #[test]
    fn input_ctrl_v_respects_max_len() {
        let writer = MockClipboard::new();
        let mut input = with_fakes(InputConfig::new().clipboard(true).max_len(4), true, &writer);
        input.input(ctrl('v'));
        assert_eq!(input.text(), "from");
    }

    #[test]
    fn input_ctrl_c_on_empty_input_leaves_clipboard_alone() {
        let writer = MockClipboard::new();
        let mut input = with_fakes(InputConfig::new().clipboard(true), true, &writer);
        input.input(ctrl('c'));
        assert_eq!(writer.write_count(), 0);
    }

    /// Reader shaped like the system adapter: the full `read` saves the
    /// image to a file first; the text-only read only reports it.
    struct ImageReader(std::path::PathBuf);

    impl ClipboardProvider for ImageReader {
        fn read(&self) -> ClipboardContent {
            std::fs::write(&self.0, b"png").expect("fake save");
            ClipboardContent::Image(self.0.clone())
        }

        fn read_text(&self) -> ClipboardText {
            ClipboardText::Image
        }
    }

    /// #1663: ⌃V with an image on a text-only Input saves no temp file,
    /// inserts nothing, and shows a notice until the next key.
    #[test]
    fn input_image_paste_is_notice_no_file() {
        use ratatui::{Terminal, backend::TestBackend};
        let dir = tempfile::TempDir::new().unwrap();
        let clip = dir.path().join("clip-1663.png");
        let mut input = Input::multi_line(InputConfig::new().clipboard(true).initial("x"));
        input.set_clipboard(InputClipboard::new(
            Box::new(ImageReader(clip.clone())),
            Box::new(MockClipboard::new()),
        ));

        input.input(ctrl('v'));
        assert!(!clip.exists(), "an image paste must not write a file");
        assert_eq!(input.text(), "x");
        assert_eq!(input.notice(), Some(IMAGE_PASTE_NOTICE));

        let mut term = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let theme = crate::tui::theme::Theme::dark();
        term.draw(|f| super::super::render(&input, f, f.area(), &theme, true))
            .unwrap();
        let screen: String = term
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(
            screen.contains(IMAGE_PASTE_NOTICE),
            "notice not drawn: {screen:?}"
        );

        input.input(Event::Key(KeyEvent::new(
            KeyCode::Char('y'),
            KeyModifiers::NONE,
        )));
        assert_eq!(input.notice(), None, "the next key clears the notice");
    }

    #[test]
    fn input_clipboard_unavailable_is_noop() {
        let writer = MockClipboard::will_fail("clipboard unavailable");
        let mut input = Input::multi_line(InputConfig::new().clipboard(true).initial("x"));
        input.set_clipboard(InputClipboard::new(
            Box::new(FakeReader(|| ClipboardContent::Unavailable)),
            Box::new(writer.clone()),
        ));
        assert!(!input.input(ctrl('v')));
        assert!(!input.input(ctrl('c')));
        assert_eq!(input.text(), "x");
        assert_eq!(writer.write_count(), 0);
    }
}
