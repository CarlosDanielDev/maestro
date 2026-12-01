use super::PrReviewScreen;
use crate::tui::icons::{self, IconId};
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

pub(super) fn draw_submit_review(
    screen: &PrReviewScreen,
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
) {
    let pr = match screen.current_pr {
        Some(ref pr) => pr,
        None => return,
    };

    let title = format!("Review PR #{}", pr.number);
    let block = theme
        .styled_block(&title, false)
        .border_style(Style::default().fg(theme.accent_info));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let events = [
        crate::provider::types::ReviewEvent::Comment,
        crate::provider::types::ReviewEvent::Approve,
        crate::provider::types::ReviewEvent::RequestChanges,
    ];

    let mut lines = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "  Review Type: ",
            Style::default().fg(theme.text_secondary),
        )]),
    ];

    // Show review type selector
    for event in &events {
        let is_selected = *event == screen.form.event;
        let marker = if is_selected {
            format!("{} ", icons::get(IconId::DotFill))
        } else {
            format!("{} ", icons::get(IconId::Circle))
        };
        let style = if is_selected {
            Style::default()
                .fg(theme.accent_success)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text_primary)
        };
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled(marker, style),
            Span::styled(event.label(), style),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![Span::styled(
        "  Comment: ",
        Style::default().fg(theme.text_secondary),
    )]));

    // Show body text with cursor
    let body_display = if screen.form.body.is_empty() {
        "│".to_string()
    } else {
        format!("{}│", screen.form.body)
    };
    lines.push(Line::from(vec![
        Span::raw("    "),
        Span::styled(body_display, Style::default().fg(theme.text_primary)),
    ]));

    f.render_widget(Paragraph::new(lines), inner);
}
