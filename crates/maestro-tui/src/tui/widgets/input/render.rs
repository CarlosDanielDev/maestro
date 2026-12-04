//! Render path for the canonical `Input` (#963).
//!
//! Reuses `screens::wrap` (`wrap_lines` + `scroll_offset_for_cursor`) so the
//! widget wraps and scrolls identically to the prompt editor, then places the
//! terminal cursor manually. The wrap/scroll math is factored into `visible`
//! so it stays unit-testable without a `Frame`.
//!
//! With [`InputConfig::highlight`](super::InputConfig::highlight) set (#967),
//! the text is styled by the #964 engine and the styled spans are cut at the
//! same places the plain wrap cuts. The cursor always comes from the plain
//! wrap, so styling can never move it.

use super::core::Input;
use super::highlight::{HighlightSet, highlight};
use crate::tui::screens::wrap::{scroll_offset_for_cursor, wrap_lines};
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};

/// Wrap the input to `viewport_width`, scroll so the cursor row is visible,
/// and return `(visible visual lines, cursor position relative to the
/// viewport top-left)`. Pure — no terminal needed.
pub(crate) fn visible(
    input: &Input,
    viewport_width: u16,
    visible_height: u16,
) -> (Vec<String>, (u16, u16)) {
    let (row, col) = input.cursor();
    let wrapped = wrap_lines(input.lines(), (row, col), viewport_width);
    let height = (visible_height as usize).max(1);
    let offset = scroll_offset_for_cursor(wrapped.cursor.0 as usize, height);
    let vis: Vec<String> = wrapped
        .lines
        .into_iter()
        .skip(offset)
        .take(height)
        .collect();
    let cur_row = (wrapped.cursor.0 as usize).saturating_sub(offset) as u16;
    (vis, (cur_row, wrapped.cursor.1))
}

/// The styled counterpart of [`visible`]: the same visual rows, scrolled the
/// same way, with each row's spans carrying the highlight styles.
fn styled_visible(
    input: &Input,
    theme: &Theme,
    set: HighlightSet,
    viewport_width: u16,
    visible_height: u16,
) -> Vec<Line<'static>> {
    let wrapped = wrap_lines(input.lines(), input.cursor(), viewport_width);
    let height = (visible_height as usize).max(1);
    let offset = scroll_offset_for_cursor(wrapped.cursor.0 as usize, height);
    // `highlight` keeps every char and splits on `\n`, so styled line `i` is
    // logical line `i`.
    let styled = highlight(&input.text(), theme, set);
    input
        .lines()
        .iter()
        .zip(styled)
        .flat_map(|(logical, line)| {
            let rows = wrap_lines(&[logical], (0, 0), viewport_width).lines;
            let lens: Vec<usize> = rows.iter().map(|r| r.chars().count()).collect();
            split_spans(line, &lens)
        })
        .skip(offset)
        .take(height)
        .collect()
}

/// Cut one styled line into rows of `lens` chars each. A span that crosses a
/// row edge is split in two, both halves keeping its style.
fn split_spans(line: Line<'static>, lens: &[usize]) -> Vec<Line<'static>> {
    let mut lens = lens.iter().copied();
    let mut left = lens.next().unwrap_or(usize::MAX);
    let mut rows = Vec::new();
    let mut row: Vec<Span<'static>> = Vec::new();
    for span in line.spans {
        let mut text: &str = &span.content;
        while !text.is_empty() {
            if left == 0 {
                rows.push(Line::from(std::mem::take(&mut row)));
                left = lens.next().unwrap_or(usize::MAX);
            }
            let cut = text.char_indices().nth(left).map_or(text.len(), |(b, _)| b);
            left -= text[..cut].chars().count();
            row.push(Span::styled(text[..cut].to_string(), span.style));
            text = &text[cut..];
        }
    }
    rows.push(Line::from(row));
    rows
}

/// Draw the input into `area`. Renders placeholder text when empty; when
/// `focused`, positions the terminal cursor.
pub fn render(input: &Input, f: &mut Frame, area: Rect, theme: &Theme, focused: bool) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    // One empty row only: after Ctrl+J on an empty field ("\n") the caret
    // is on row 2, so the text path must draw it there.
    if input.lines().len() == 1 && input.is_empty() && !input.placeholder().is_empty() {
        let ph = Paragraph::new(Line::from(input.placeholder().to_string()))
            .style(Style::default().fg(theme.text_muted));
        f.render_widget(ph, area);
        if focused {
            f.set_cursor_position((area.x, area.y));
        }
        draw_notice(input, f, area, theme);
        return;
    }

    let (lines, (cur_row, cur_col)) = visible(input, area.width, area.height);
    let text: Vec<Line> = match input.highlight() {
        None => lines.into_iter().map(Line::from).collect(),
        Some(set) => styled_visible(input, theme, set, area.width, area.height),
    };
    f.render_widget(
        Paragraph::new(text).style(Style::default().fg(theme.text_primary)),
        area,
    );

    if focused {
        let cx = area
            .x
            .saturating_add(cur_col)
            .min(area.right().saturating_sub(1));
        let cy = area
            .y
            .saturating_add(cur_row)
            .min(area.bottom().saturating_sub(1));
        f.set_cursor_position((cx, cy));
    }
    draw_notice(input, f, area, theme);
}

/// A one-key notice (e.g. ⌃V found an image, #1663) on the field's last
/// row, right-aligned in the warning colour, over the text it covers.
fn draw_notice(input: &Input, f: &mut Frame, area: Rect, theme: &Theme) {
    let Some(notice) = input.notice() else { return };
    let width = (notice.chars().count() as u16).min(area.width);
    let row = Rect::new(area.right() - width, area.bottom() - 1, width, 1);
    f.render_widget(
        Paragraph::new(notice.to_string()).style(Style::default().fg(theme.accent_warning)),
        row,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::widgets::input::InputConfig;
    use ratatui::widgets::Widget;

    #[test]
    fn single_line_visible_maps_cursor() {
        let mut input = Input::single_line(InputConfig::new());
        input.set_text("hello");
        let (lines, cursor) = visible(&input, 20, 3);
        assert_eq!(lines, vec!["hello".to_string()]);
        assert_eq!(cursor, (0, 5));
    }

    #[test]
    fn multi_line_wraps_long_line_and_maps_cursor() {
        let mut input = Input::multi_line(InputConfig::new());
        input.set_text("abcdef"); // width 4 → wraps to "abcd" / "ef"
        let (lines, cursor) = visible(&input, 4, 5);
        assert_eq!(lines, vec!["abcd".to_string(), "ef".to_string()]);
        // Cursor sits after "ef" on the second visual row.
        assert_eq!(cursor, (1, 2));
    }

    #[test]
    fn empty_input_visible_is_one_blank_row() {
        let input = Input::multi_line(InputConfig::new());
        let (lines, cursor) = visible(&input, 10, 3);
        assert_eq!(lines, vec![String::new()]);
        assert_eq!(cursor, (0, 0));
    }

    use crate::tui::widgets::input::highlight::HighlightSet;
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, style::Modifier};

    /// Render `input` focused into a `w`×`h` buffer; returns it with the cursor.
    fn draw(input: &Input, w: u16, h: u16) -> (Buffer, (u16, u16)) {
        let mut term = Terminal::new(TestBackend::new(w, h)).expect("test backend");
        let theme = Theme::dark();
        term.draw(|f| render(input, f, f.area(), &theme, true))
            .expect("draw");
        let pos = term.get_cursor_position().expect("cursor");
        (term.backend().buffer().clone(), (pos.x, pos.y))
    }

    fn rich(text: &str) -> Input {
        let mut input = Input::multi_line(InputConfig::new().highlight(HighlightSet::ALL));
        input.set_text(text);
        input
    }

    fn row_text(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    #[test]
    fn input_render_applies_highlight_set() {
        let theme = Theme::dark();
        let (buf, _) = draw(&rich("#946 @carlos\n**bold**"), 20, 3);
        assert_eq!(row_text(&buf, 0).trim_end(), "#946 @carlos");
        assert_eq!(row_text(&buf, 1).trim_end(), "**bold**");
        // `#946` and `@carlos` take the identifier style.
        for x in [0, 3, 5, 11] {
            assert_eq!(buf[(x, 0)].fg, theme.accent_identifier, "cell {x}");
            assert!(buf[(x, 0)].modifier.contains(Modifier::BOLD), "cell {x}");
        }
        // The space between them stays plain.
        assert_eq!(buf[(4, 0)].fg, theme.text_primary);
        // `**` markers muted, the body bold.
        assert_eq!(buf[(0, 1)].fg, theme.text_muted);
        assert!(buf[(2, 1)].modifier.contains(Modifier::BOLD));
        assert!(!buf[(0, 1)].modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn input_highlight_wrap_keeps_cursor() {
        let theme = Theme::dark();
        // Width 6: "see @c" / "arlos " / "now". The mention is split across rows.
        let input = rich("see @carlos now");
        let (buf, cursor) = draw(&input, 6, 4);
        let (plain, plain_cursor) = visible(&input, 6, 4);
        for (y, want) in plain.iter().enumerate() {
            assert_eq!(row_text(&buf, y as u16).trim_end(), want.trim_end());
        }
        // Both halves of `@carlos` keep the identifier style.
        assert_eq!(buf[(4, 0)].fg, theme.accent_identifier);
        assert_eq!(buf[(0, 1)].fg, theme.accent_identifier);
        assert_eq!(buf[(4, 1)].fg, theme.accent_identifier);
        assert_eq!(buf[(5, 1)].fg, theme.text_primary);
        // Cursor at end of text: row 2, after "now" — same as the plain map.
        assert_eq!(cursor, (3, 2));
        assert_eq!((cursor.1, cursor.0), plain_cursor);
    }

    #[test]
    fn input_highlight_multibyte_cursor() {
        use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
        let theme = Theme::dark();
        // `日本` are 2 columns each; `ï`, `é` 1 column; all multi-byte.
        // Width 10: "日本 **naï" (4+1+2+3) / "ve** @josé".
        let mut input = rich("日本 **naïve** @josé");
        for _ in 0..9 {
            input.input(Event::Key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)));
        }
        assert_eq!(input.cursor(), (0, 9)); // on the `e` of `naïve`
        let (buf, cursor) = draw(&input, 10, 3);
        assert_eq!(buf[(0, 0)].symbol(), "日");
        assert_eq!(buf[(9, 0)].symbol(), "ï");
        assert!(buf[(9, 0)].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(1, 1)].symbol(), "e");
        assert!(buf[(1, 1)].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(2, 1)].fg, theme.text_muted);
        // `é` is not an ASCII name char: the mention is `@jos`, `é` stays plain.
        assert_eq!(buf[(8, 1)].fg, theme.accent_identifier);
        assert_eq!(buf[(9, 1)].symbol(), "é");
        assert_eq!(buf[(9, 1)].fg, theme.text_primary);
        // The caret sits on the `e`, inside the bold span, on the wrapped row.
        assert_eq!(cursor, (1, 1));
        assert_eq!(visible(&input, 10, 3).1, (cursor.1, cursor.0));
    }

    #[test]
    fn input_placeholder_only_on_one_empty_row() {
        let mut input = Input::multi_line(InputConfig::new().placeholder("type"));
        let (buf, cursor) = draw(&input, 10, 3);
        assert_eq!(row_text(&buf, 0).trim_end(), "type");
        assert_eq!(cursor, (0, 0));
        // Enter on an empty field: "\n", caret on row 2. No placeholder.
        input.input(crossterm::event::Event::Key(
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Enter,
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
        assert_eq!(input.lines().len(), 2);
        let (buf, cursor) = draw(&input, 10, 3);
        assert_eq!(row_text(&buf, 0).trim_end(), "");
        assert_eq!(cursor, (0, 1));
    }

    #[test]
    fn input_plain_config_render_parity() {
        let theme = Theme::dark();
        let mut input = Input::multi_line(InputConfig::new());
        input.set_text("#946 @carlos **bold**\nsecond line that wraps");
        assert_eq!(input.highlight(), None);
        let (got, cursor) = draw(&input, 12, 4);
        // The pre-#967 render: plain visible lines, one `text_primary` style.
        let (lines, _) = visible(&input, 12, 4);
        let mut want = Buffer::empty(got.area);
        Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>())
            .style(Style::default().fg(theme.text_primary))
            .render(want.area, &mut want);
        assert_eq!(got, want);
        assert_eq!(cursor, (10, 3));
    }
}
