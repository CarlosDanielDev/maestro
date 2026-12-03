//! The composer editor is the canonical `Input` (#969).

use super::*;
use crate::tui::theme::Theme;
use crate::tui::widgets::input::Input;
use crate::tui::widgets::input::highlight::HighlightSet;
use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, style::Modifier};

const W: u16 = 60;
const H: u16 = 24;

/// Draw the screen; returns the buffer and the terminal cursor.
fn draw(screen: &mut PromptInputScreen) -> (Buffer, (u16, u16)) {
    let mut term = Terminal::new(TestBackend::new(W, H)).expect("test backend");
    let theme = Theme::dark();
    term.draw(|f| screen.draw(f, f.area(), &theme))
        .expect("draw");
    let pos = term.get_cursor_position().expect("cursor");
    (term.backend().buffer().clone(), (pos.x, pos.y))
}

fn row_text(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// `(x, y)` of the first cell where `needle` starts.
fn find(buf: &Buffer, needle: &str) -> (u16, u16) {
    (0..buf.area.height)
        .find_map(|y| {
            let row = row_text(buf, y);
            row.find(needle)
                .map(|b| (row[..b].chars().count() as u16, y))
        })
        .unwrap_or_else(|| panic!("`{needle}` not rendered"))
}

#[test]
fn prompt_input_editor_is_input() {
    let screen = mock_screen();
    let editor: &Input = &screen.editor;
    assert!(!editor.is_single_line(), "the composer is multi-line");
    // Off: the screen owns Ctrl+V (images too), and ⌃K never opens on
    // PromptInput, so `copy input` could not reach this field anyway.
    assert!(!editor.clipboard_on(), "screen keeps Ctrl+V");
    assert_eq!(editor.highlight(), Some(HighlightSet::ALL));
    assert_eq!(editor.placeholder(), "Type your prompt here...");
}

#[test]
fn prompt_input_uses_shared_highlight() {
    let theme = Theme::dark();
    let mut screen = screen_with_prompt("fix #10 **now**");
    let (buf, _) = draw(&mut screen);
    let (x, y) = find(&buf, "fix #10 **now**");
    // `#10`: the identifier style from the shared engine.
    for dx in 4..7 {
        assert_eq!(
            buf[(x + dx, y)].fg,
            theme.accent_identifier,
            "ref cell {dx}"
        );
        assert!(buf[(x + dx, y)].modifier.contains(Modifier::BOLD));
    }
    // Markdown: `**` markers muted, the body bold. The old local call only
    // colored refs, so this is the shared engine's markdown layer.
    assert_eq!(buf[(x + 8, y)].fg, theme.text_muted, "`**` marker muted");
    assert!(
        buf[(x + 10, y)].modifier.contains(Modifier::BOLD),
        "body bold"
    );
}

#[test]
fn prompt_input_ctrl_j_on_empty_prompt_moves_caret_down() {
    // Ctrl+J on an empty prompt: the buffer is "\n". The placeholder must
    // go away and the caret must sit on the new second row, as before.
    let mut screen = mock_screen();
    let (_, before) = draw(&mut screen);
    screen.handle_input(&ctrl_key(KeyCode::Char('j')), InputMode::Normal);
    assert_eq!(screen.prompt_text(), "\n");
    let (buf, after) = draw(&mut screen);
    assert!(
        !(0..H).any(|y| row_text(&buf, y).contains("Type your prompt here")),
        "placeholder hidden once the buffer has a newline"
    );
    assert_eq!(after, (before.0, before.1 + 1), "caret on the new row");
}
