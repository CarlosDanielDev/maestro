//! The PRD doc strip (#1270, design §02.5): the file, six health glyphs,
//! `n/6` complete, then save and pull state. Replaces the counts header.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::prd::model::Prd;
use crate::tui::screens::prd::chips::{save_chip, sync_chip};
use crate::tui::screens::prd::health::SectionHealth;
use crate::tui::screens::prd::state::{PrdScreen, PrdSection};
use crate::tui::theme::Theme;
use chrono::Utc;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

/// The file the PRD is saved to, relative to the repo root.
pub const PRD_FILE_LABEL: &str = ".maestro/prd.toml";

/// The glyph and colour for one health level. Shared by the doc strip and
/// the section list, so both read the same.
pub fn health_span(health: SectionHealth, theme: &Theme) -> Span<'static> {
    match health {
        SectionHealth::Complete => Span::styled("✓", Style::default().fg(theme.accent_success)),
        SectionHealth::Thin => Span::styled(
            "!",
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
        ),
        SectionHealth::Empty => Span::styled("○", Style::default().fg(theme.text_muted)),
    }
}

pub fn draw_doc_strip(f: &mut Frame, area: Rect, screen: &PrdScreen, prd: &Prd, theme: &Theme) {
    let dirty_marker = if screen.dirty { "*" } else { "" };
    let title = format!(" PRD{dirty_marker} — focus: {} ", screen.focus.label());
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent_identifier))
        .title(title);

    let muted = Style::default().fg(theme.text_secondary);
    let now = Utc::now();
    let mut spans = vec![Span::styled(format!(" {PRD_FILE_LABEL}  "), muted)];
    let mut complete = 0;
    for section in PrdSection::ALL {
        let health = section.health(prd, now);
        if health == SectionHealth::Complete {
            complete += 1;
        }
        spans.push(health_span(health, theme));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(
        format!(" {complete}/{} complete   ", PrdSection::ALL.len()),
        muted,
    ));
    if let Some(chip) = sync_chip(&screen.sync_status, theme) {
        spans.push(chip);
        spans.push(Span::raw("  "));
    }
    if let Some(chip) = save_chip(&screen.save_status, screen.dirty, theme) {
        spans.push(chip);
    }

    f.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}
