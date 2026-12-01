//! The issues list and preview of the issues browser (#1268): milestone
//! group headers, one row per issue with a state glyph and columns that drop
//! as the pane narrows, and a preview with a metadata line over the body.

use super::row::{RowInfo, RowState};
use super::{FilterMode, FocusPane, IssueBrowserScreen, sanitize_for_terminal};
use crate::tui::ds::md_block::md_block;
use crate::tui::icons::{self, IconId};
use crate::tui::marquee::{MarqueeConfig, needs_scroll, visible_slice};
use crate::tui::theme::Theme;
use crate::tui::widgets::focused_selection_style;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

/// One visual line of the list: a milestone header, or the row at this
/// position in `filtered_indices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ListLine {
    Header {
        milestone: Option<u64>,
        shown: usize,
    },
    Issue(usize),
}

/// Which columns fit a pane of `width` cells, and how wide the title is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columns {
    labels: bool,
    milestone: bool,
    state: bool,
    title: usize,
}

const LABEL_W: usize = 16;
const MILESTONE_W: usize = 7;
const STATE_W: usize = 12;
const READINESS_W: usize = 6;
/// cursor, marker, glyph, space, `#` and five number cells, space.
const PREFIX_W: usize = 11;

impl Columns {
    fn for_width(width: usize) -> Self {
        let labels = width >= 100;
        let milestone = width >= 70;
        let state = width >= 80;
        // Each optional column is its cells plus the spaces around it.
        let fixed = PREFIX_W
            + READINESS_W
            + 2
            + if milestone { MILESTONE_W + 2 } else { 0 }
            + if labels { LABEL_W + 1 } else { 0 }
            + if state { STATE_W + 1 } else { 0 };
        Self {
            labels,
            milestone,
            state,
            title: width.saturating_sub(fixed).max(8),
        }
    }
}

/// Exactly `width` cells of `text`: cut with `...` when too long, padded
/// with spaces when short.
fn fit(text: &str, width: usize) -> String {
    let count = text.chars().count();
    let mut out: String = if count > width && width > 3 {
        text.chars().take(width - 3).chain("...".chars()).collect()
    } else {
        text.chars().take(width).collect()
    };
    let pad = width.saturating_sub(out.chars().count());
    out.push_str(&" ".repeat(pad));
    out
}

fn state_color(state: RowState, theme: &Theme) -> Color {
    match state {
        RowState::Running => theme.status_running,
        RowState::Blocked => theme.accent_error,
        RowState::InProgress => theme.accent_warning,
        RowState::PrOpen => theme.accent_info,
        RowState::Free => theme.text_muted,
    }
}

fn readiness_text(readiness: (usize, usize)) -> String {
    let (have, total) = readiness;
    if have == total {
        format!("✓ {have}/{total}")
    } else {
        format!("! {have}/{total}")
    }
}

impl IssueBrowserScreen {
    /// The list as drawn: a header before each milestone group, then its rows.
    /// `filtered_indices` is already grouped by milestone (`reapply_filters`).
    pub(super) fn list_lines(&self) -> Vec<ListLine> {
        let mut lines = Vec::with_capacity(self.filtered_indices.len() * 2);
        let mut current: Option<Option<u64>> = None;
        for (display_idx, &issue_idx) in self.filtered_indices.iter().enumerate() {
            let milestone = self.issues[issue_idx].milestone;
            if current != Some(milestone) {
                let shown = self
                    .filtered_indices
                    .iter()
                    .filter(|&&i| self.issues[i].milestone == milestone)
                    .count();
                lines.push(ListLine::Header { milestone, shown });
                current = Some(milestone);
            }
            lines.push(ListLine::Issue(display_idx));
        }
        lines
    }

    pub(super) fn draw_issue_list(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let title = if self.filter_mode != FilterMode::None {
            format!(
                " {} Issues — Filter: {} ",
                icons::get(IconId::IssueOpened),
                self.filter_text
            )
        } else {
            format!(" {} Issues ", icons::get(IconId::IssueOpened))
        };

        let is_list_focused = self.focus == FocusPane::List;
        let block = theme.styled_block(&title, is_list_focused);

        if self.loading {
            let frame = crate::tui::spinner::graph_node_frame(
                self.spinner_tick,
                crate::icon_mode::use_nerd_font(),
            );
            let para = Paragraph::new(format!("  {frame} Loading…"))
                .style(Style::default().fg(theme.accent_warning))
                .block(block);
            f.render_widget(para, area);
            return;
        }

        if self.filtered_indices.is_empty() {
            let msg = if self.issues.is_empty() {
                "  No issues found"
            } else {
                "  No issues match the filter"
            };
            let para = Paragraph::new(msg)
                .style(Style::default().fg(theme.text_secondary))
                .block(block);
            f.render_widget(para, area);
            return;
        }

        let inner = block.inner(area);
        self.last_visible_height = inner.height as usize;
        let columns = Columns::for_width(inner.width as usize);

        // Advance the marquee for the selected title when it overflows.
        if let Some(&idx) = self.filtered_indices.get(self.selected) {
            let len = sanitize_for_terminal(&self.issues[idx].title)
                .chars()
                .count();
            self.marquee
                .advance(len.saturating_sub(columns.title), &MarqueeConfig::default());
        }

        let lines: Vec<Line> = self
            .list_lines()
            .into_iter()
            .skip(self.scroll_offset)
            .take(self.last_visible_height)
            .map(|line| match line {
                ListLine::Header { milestone, shown } => {
                    let name = match milestone {
                        Some(m) => format!("milestone #{m}"),
                        None => "no milestone".to_string(),
                    };
                    Line::from(Span::styled(
                        format!(" {name} · {shown} shown"),
                        Style::default().fg(theme.accent_info),
                    ))
                }
                ListLine::Issue(display_idx) => self.issue_line(display_idx, columns, theme),
            })
            .collect();

        f.render_widget(Paragraph::new(lines).block(block), area);
    }

    fn issue_line(&self, display_idx: usize, columns: Columns, theme: &Theme) -> Line<'static> {
        let issue_idx = self.filtered_indices[display_idx];
        let issue = &self.issues[issue_idx];
        let info: &RowInfo = &self.rows[issue_idx];
        let is_selected = display_idx == self.selected;
        let is_multi = self.selected_set.contains(&issue.number);

        let marker = if is_multi {
            icons::get(IconId::CheckCircleFill)
        } else {
            " "
        };
        let cursor = if is_selected {
            icons::get(IconId::ChevronRight)
        } else {
            " "
        };

        let row_style = if is_selected {
            focused_selection_style(theme)
        } else if is_multi {
            Style::default().fg(theme.accent_success)
        } else {
            Style::default().fg(theme.text_primary)
        };
        let glyph_style = if is_selected {
            row_style
        } else {
            Style::default().fg(state_color(info.state, theme))
        };

        let title = sanitize_for_terminal(&issue.title);
        let title_text = if is_selected && needs_scroll(title.chars().count(), columns.title) {
            visible_slice(&title, self.marquee.offset, columns.title)
        } else {
            title
        };

        let mut spans = vec![
            Span::styled(format!("{cursor}{marker}"), row_style),
            Span::styled(format!("{} ", info.state.glyph()), glyph_style),
            Span::styled(format!("#{:<5} ", issue.number), row_style),
            Span::styled(fit(&title_text, columns.title), row_style),
        ];
        let secondary = if is_selected {
            row_style
        } else {
            Style::default().fg(theme.text_secondary)
        };
        if columns.labels {
            let labels = issue.labels.join(", ");
            spans.push(Span::styled(
                format!(" {}", fit(&labels, LABEL_W)),
                secondary,
            ));
        }
        if columns.milestone {
            let ms = issue.milestone.map_or("-".to_string(), |m| format!("#{m}"));
            spans.push(Span::styled(
                format!(" {} ", fit(&ms, MILESTONE_W)),
                secondary,
            ));
        }
        let ready_style = if info.readiness.0 == info.readiness.1 {
            secondary
        } else {
            Style::default().fg(theme.accent_warning)
        };
        spans.push(Span::styled(
            format!(" {} ", fit(&readiness_text(info.readiness), READINESS_W)),
            ready_style,
        ));
        if columns.state {
            spans.push(Span::styled(
                format!("{} ", fit(info.state.word(), STATE_W)),
                secondary,
            ));
        }
        Line::from(spans)
    }

    pub(super) fn draw_preview(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let is_focused = self.focus == FocusPane::Preview;
        let block = theme.styled_block("Preview", is_focused);

        let Some(&idx) = self.filtered_indices.get(self.selected) else {
            let para = Paragraph::new("  Select an issue to preview")
                .style(Style::default().fg(theme.text_secondary))
                .block(block);
            f.render_widget(para, area);
            return;
        };
        let issue = &self.issues[idx];
        let info = &self.rows[idx];
        let inner = block.inner(area);
        f.render_widget(block, area);

        let header_height = 4u16;
        if inner.height <= header_height {
            return;
        }

        let labels = if issue.labels.is_empty() {
            "no labels".to_string()
        } else {
            issue.labels.join(", ")
        };
        let blocked = if info.blocked_by.is_empty() {
            "none declared".to_string()
        } else {
            info.blocked_by
                .iter()
                .map(|n| format!("#{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let milestone = issue
            .milestone
            .map_or("no milestone".to_string(), |m| format!("milestone #{m}"));
        let meta = format!(
            "{milestone}  ·  blocked by {blocked}  ·  ready {}/{}  ·  {}",
            info.readiness.0,
            info.readiness.1,
            info.state.word()
        );
        let header_lines = vec![
            Line::from(Span::styled(
                sanitize_for_terminal(&issue.title),
                Style::default()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                labels,
                Style::default().fg(theme.accent_warning),
            )),
            Line::from(Span::styled(
                meta,
                Style::default().fg(theme.text_secondary),
            )),
            Line::from(Span::styled(
                "─".repeat(inner.width.saturating_sub(2) as usize),
                Style::default().fg(theme.border_inactive),
            )),
        ];
        f.render_widget(
            Paragraph::new(header_lines),
            Rect::new(inner.x, inner.y, inner.width, header_height),
        );

        let body_height = inner.height.saturating_sub(header_height);
        if body_height > 0 {
            let body_area = Rect::new(
                inner.x + 1,
                inner.y + header_height,
                inner.width.saturating_sub(2),
                body_height,
            );
            let body = sanitize_for_terminal(&issue.body);
            let rendered = md_block(&body, theme, body_area.width);
            let paragraph = Paragraph::new(rendered)
                .scroll((self.preview_scroll, 0))
                .wrap(Wrap { trim: false });
            f.render_widget(paragraph, body_area);
        }
    }
}
