//! The ⌃K palette's `copy input` (#1648). There is no copy chord: ⌃C stays
//! the global exit (#1260), and the other candidates are eaten by the
//! terminal or mean something else, so copying a field is a palette command.

use tracing::warn;

use crate::tui::app::App;
use crate::tui::clipboard_toast::CopyToastKind;
use crate::tui::ds::palette::{Entry, Run};
use crate::tui::navigation::registry::PaletteCommand;
use crate::tui::widgets::input::Input;

const COPY_INPUT: Run = Run::Command(PaletteCommand::CopyInput);

/// `input` when it has the clipboard on: the only field `copy input` acts on.
fn clipboard_field(input: Option<&Input>) -> Option<&Input> {
    input.filter(|i| i.clipboard_on())
}

/// Drop `copy input` from the palette unless `target` has the clipboard on.
fn keep_copy_input(entries: &mut Vec<Entry>, target: Option<&Input>) {
    if clipboard_field(target).is_none() {
        entries.retain(|e| e.run != COPY_INPUT);
    }
}

/// Copy `target`'s whole buffer; returns the toast to show.
fn copy_input(target: Option<&Input>) -> (CopyToastKind, String) {
    let copied = clipboard_field(target).map(Input::copy_all);
    match copied {
        Some(Ok(n)) if n > 0 => {
            let unit = if n == 1 { "char" } else { "chars" };
            (CopyToastKind::Success, format!("copied {n} {unit}"))
        }
        // The error stays in the trace log; the toast has a fixed message so
        // arboard internals (socket paths) never reach a screen-share.
        Some(Err(e)) => {
            warn!(error = %e, "copy input: clipboard write failed");
            (CopyToastKind::Error, "clipboard unavailable".to_string())
        }
        Some(Ok(_)) | None => (CopyToastKind::Error, "nothing to copy".to_string()),
    }
}

impl App {
    /// The field the active screen is on, if any (`Screen::focused_input`).
    pub(crate) fn focused_input(&self) -> Option<&Input> {
        crate::tui::ui::active_screen(self).and_then(|s| s.focused_input())
    }

    /// Palette rows for ⌃K: `copy input` only over a clipboard-on field.
    pub(crate) fn palette_keep_copy_input(&self, entries: &mut Vec<Entry>) {
        keep_copy_input(entries, self.focused_input());
    }

    /// Run `copy input` and show the result in the copy toast.
    pub(crate) fn run_copy_input(&mut self) {
        let (kind, message) = copy_input(self.focused_input());
        self.set_copy_toast(kind, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::TuiMode;
    use crate::tui::clipboard::testing::MockClipboard;
    use crate::tui::ds::palette::{self, PaletteState};
    use crate::tui::navigation::registry::registry;
    use crate::tui::screens::prompt_input::{ClipboardContent, ClipboardProvider};
    use crate::tui::widgets::input::{InputClipboard, InputConfig};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    /// Test-only setup: the field is built here with a fake writer, so the
    /// test needs no real screen or system clipboard.
    /// Read side: `copy input` never reads.
    struct NoRead;

    impl ClipboardProvider for NoRead {
        fn read(&self) -> ClipboardContent {
            ClipboardContent::Empty
        }
    }

    fn field(clipboard: bool, text: &str, writer: &MockClipboard) -> Input {
        let mut input = Input::multi_line(InputConfig::new().clipboard(clipboard).initial(text));
        input.set_clipboard(InputClipboard::new(
            Box::new(NoRead),
            Box::new(writer.clone()),
        ));
        input
    }

    fn lists_copy_input(entries: &[Entry]) -> bool {
        entries.iter().any(|e| e.label == "copy input")
    }

    #[tokio::test]
    async fn palette_lists_copy_input_only_with_clipboard() {
        let writer = MockClipboard::new();
        let on = field(true, "text", &writer);
        let off = field(false, "text", &writer);
        let all = palette::entries(registry(), TuiMode::Dashboard, |_| None);
        for (target, listed) in [(None, false), (Some(&off), false), (Some(&on), true)] {
            let mut entries = all.clone();
            keep_copy_input(&mut entries, target);
            assert_eq!(lists_copy_input(&entries), listed, "clipboard on: {listed}");
        }

        // ⌃K on a screen with no focused field: not listed.
        let mut app = crate::tui::make_test_app("maestro-copy-input-list");
        app.tui_mode = TuiMode::Dashboard;
        let ctrl_k = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
        let _ = crate::tui::input_handler::handle_key(&mut app, ctrl_k).await;
        let open = app.palette.as_ref().expect("⌃K opens the palette");
        assert!(!open.matches().iter().any(|(e, _)| e.label == "copy input"));
    }

    #[test]
    fn palette_copy_input_copies_buffer_with_feedback() {
        let writer = MockClipboard::new();
        let input = field(true, "line one\nline two", &writer);
        let (kind, message) = copy_input(Some(&input));
        assert_eq!(writer.recorded_writes(), vec!["line one\nline two"]);
        assert!(matches!(kind, CopyToastKind::Success));
        assert_eq!(message, "copied 17 chars");

        // An empty field copies nothing and says so.
        let empty_writer = MockClipboard::new();
        let empty = field(true, "", &empty_writer);
        let (kind, message) = copy_input(Some(&empty));
        assert_eq!(empty_writer.write_count(), 0);
        assert!(matches!(kind, CopyToastKind::Error));
        assert_eq!(message, "nothing to copy");
    }

    #[test]
    fn palette_copy_input_unavailable_is_notice() {
        let writer = MockClipboard::will_fail("no display: /run/user/1000/wayland-0");
        let input = field(true, "text", &writer);
        let (kind, message) = copy_input(Some(&input));
        assert!(matches!(kind, CopyToastKind::Error));
        // A fixed message: arboard internals never reach the screen.
        assert_eq!(message, "clipboard unavailable");
    }

    #[tokio::test]
    async fn palette_copy_input_runs_from_palette() {
        // The dispatch arm: ⏎ on `copy input` sets the copy toast. No real
        // screen has a focused field yet, so there is nothing to copy.
        let mock = MockClipboard::new();
        let mut app =
            crate::tui::make_test_app("maestro-copy-input-run").with_clipboard(Box::new(mock));
        app.tui_mode = TuiMode::Dashboard;
        let all = palette::entries(registry(), TuiMode::Dashboard, |_| None);
        let copy: Vec<Entry> = all.into_iter().filter(|e| e.run == COPY_INPUT).collect();
        app.palette = Some(PaletteState::new(copy));
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let _ = crate::tui::input_handler::handle_key(&mut app, enter).await;
        assert!(app.palette.is_none(), "⏎ closes the palette");
        let toast = app.copy_toast.as_ref().expect("feedback on screen");
        assert_eq!(toast.message, "nothing to copy");
    }
}
