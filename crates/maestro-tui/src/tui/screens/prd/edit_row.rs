//! The new goal / non-goal row (#972): a `+` marker, then the canonical
//! `Input` drawn with `widgets::input::render`, so the terminal cursor sits
//! where the next key lands instead of a fake `_` at the end.

use crate::tui::theme::Theme;
use crate::tui::widgets::input::{Input, render};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, List, ListItem},
};

const MARKER: &str = "  + ";

/// Draw the section list in `block`; with an open `buffer`, add the edit row
/// after `items` and draw the input over it. The row is skipped when it falls
/// below the area, the same clip the list applies.
pub(super) fn draw_list(
    f: &mut Frame,
    area: Rect,
    block: Block<'_>,
    mut items: Vec<ListItem<'_>>,
    buffer: Option<&Input>,
    theme: &Theme,
) {
    let inner = block.inner(area);
    let row = items.len() as u16;
    if buffer.is_some() {
        items.push(ListItem::new(Line::from(Span::styled(
            MARKER,
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
        ))));
    }
    f.render_widget(List::new(items).block(block), area);

    let Some(buffer) = buffer else { return };
    let marker = MARKER.len() as u16;
    if row >= inner.height || inner.width <= marker {
        return;
    }
    let field = Rect::new(inner.x + marker, inner.y + row, inner.width - marker, 1);
    render(buffer, f, field, theme, true);
}
