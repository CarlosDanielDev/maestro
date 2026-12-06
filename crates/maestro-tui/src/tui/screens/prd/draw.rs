//! PRD screen rendering (#321).

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::prd::model::{Prd, TimelineStatus};
use crate::tui::ds::armed::ArmedState;
use crate::tui::screens::prd::doc_strip::{draw_doc_strip, health_span};
use crate::tui::screens::prd::fit_hints::fit_hints;
use crate::tui::screens::prd::state::{EditTarget, PrdPane, PrdScreen, PrdSection};
use crate::tui::theme::Theme;
use crate::tui::widgets::armed_bar::{ARMED_BAR_HEIGHT, ArmedBar};
use chrono::Utc;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};

const HINT_GOALS: &str = "(no goals yet — press [n] to add one)";
const HINT_NON_GOALS: &str = "(no non-goals yet — press [n] to add one)";
const HINT_VISION: &str =
    "(no vision yet — synced from your PRD issue on GitHub, or press [y] to refresh)";
const HINT_STAKEHOLDERS: &str = "(none yet — edit prd.toml to add stakeholders)";
const HINT_TIMELINE: &str = "(no milestones yet — press [y] to sync from GitHub)";

pub fn draw(f: &mut Frame, area: Rect, screen: &PrdScreen, prd: &Prd, theme: &Theme) {
    let intro_height: u16 = if screen.first_view { 3 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(intro_height), // welcome banner (first view)
            Constraint::Length(3),            // doc strip (file, health, save/pull)
            Constraint::Min(10),              // body
            Constraint::Length(3),            // hints
        ])
        .split(area);

    if screen.first_view {
        draw_intro(f, chunks[0], theme);
    }
    draw_doc_strip(f, chunks[1], screen, prd, theme);
    draw_body(f, chunks[2], screen, prd, theme);
    draw_hints(f, chunks[3], screen, theme);
    if let Some(confirm) = screen.reset_confirm.as_ref() {
        confirm.render(f, area, theme);
    }
}

fn draw_intro(f: &mut Frame, area: Rect, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent_info))
        .title(" 👋 Welcome to your PRD ");
    let line = Line::from(Span::styled(
        "Live document for your project. [Tab] switches pane, [j/k] moves rows, [n] adds items, [y] syncs, [s] saves, [Esc] exits.",
        Style::default().fg(theme.text_secondary),
    ));
    f.render_widget(Paragraph::new(line).block(block), area);
}

fn draw_body(f: &mut Frame, area: Rect, screen: &PrdScreen, prd: &Prd, theme: &Theme) {
    // An armed export shows its bar above the body (#1270).
    let area = match screen.export_confirm.as_ref() {
        Some(armed) => {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(ARMED_BAR_HEIGHT), Constraint::Min(0)])
                .split(area);
            let description = "overwrites PRD.md, a file maestro did not write";
            ArmedBar::new(armed, description, std::time::Instant::now())
                .to("PRD.md")
                .render(f, rows[0], theme);
            rows[1]
        }
        None => area,
    };
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
        .split(area);

    draw_section_list(f, columns[0], screen, prd, theme);
    draw_focused_section(f, columns[1], screen, prd, theme);
}

fn draw_section_list(f: &mut Frame, area: Rect, screen: &PrdScreen, prd: &Prd, theme: &Theme) {
    let now = Utc::now();
    let items: Vec<ListItem> = PrdSection::ALL
        .iter()
        .map(|section| {
            let selected = *section == screen.focus;
            let style = selection_style(theme, selected, theme.text_primary);
            ListItem::new(Line::from(vec![
                Span::styled(" ", style),
                health_span(section.health(prd, now), theme),
                Span::styled(format!(" {}", section.label()), style),
            ]))
        })
        .collect();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if screen.pane == PrdPane::Sections {
            theme.accent_identifier
        } else {
            theme.text_secondary
        }))
        .title(" Sections ");
    f.render_widget(List::new(items).block(block), area);
}

fn draw_focused_section(f: &mut Frame, area: Rect, screen: &PrdScreen, prd: &Prd, theme: &Theme) {
    let body = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if screen.pane == PrdPane::Content {
            theme.accent_identifier
        } else {
            theme.text_secondary
        }))
        .title(format!(" {} ", screen.focus.label()));

    match screen.focus {
        PrdSection::Vision => draw_vision(f, area, body, prd, theme),
        PrdSection::Goals => draw_goals(f, area, body, screen, prd, theme),
        PrdSection::NonGoals => draw_non_goals(f, area, body, screen, prd, theme),
        PrdSection::CurrentState => draw_current_state(f, area, body, prd, theme),
        PrdSection::Stakeholders => draw_stakeholders(f, area, body, prd, theme),
        PrdSection::Timeline => draw_timeline(f, area, body, prd, theme),
    }
}

fn draw_vision(f: &mut Frame, area: Rect, block: Block<'_>, prd: &Prd, theme: &Theme) {
    let (text, color) = if prd.vision.trim().is_empty() {
        (HINT_VISION.to_string(), theme.text_secondary)
    } else {
        (prd.vision.clone(), theme.text_primary)
    };
    f.render_widget(
        Paragraph::new(text)
            .style(Style::default().fg(color))
            .wrap(Wrap { trim: true })
            .block(block),
        area,
    );
}

fn draw_goals(
    f: &mut Frame,
    area: Rect,
    block: Block<'_>,
    screen: &PrdScreen,
    prd: &Prd,
    theme: &Theme,
) {
    if prd.goals.is_empty() && screen.edit.is_none() {
        f.render_widget(
            Paragraph::new(HINT_GOALS)
                .style(Style::default().fg(theme.text_secondary))
                .block(block),
            area,
        );
        return;
    }

    let mut items: Vec<ListItem> = prd
        .goals
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let selected = i == screen.goal_cursor;
            let mark = if g.done { "[x]" } else { "[ ]" };
            let default_fg = if g.done {
                theme.text_secondary
            } else {
                theme.text_primary
            };
            let style = selection_style(theme, selected, default_fg);
            ListItem::new(Line::from(vec![
                Span::styled("  ", style),
                Span::styled(format!("{mark} "), style),
                Span::styled(g.text.clone(), style),
            ]))
        })
        .collect();

    if let Some(EditTarget::NewGoal { buffer }) = &screen.edit {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("  + {}_", buffer.text()),
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
        ))));
    }

    f.render_widget(List::new(items).block(block), area);
}

fn draw_non_goals(
    f: &mut Frame,
    area: Rect,
    block: Block<'_>,
    screen: &PrdScreen,
    prd: &Prd,
    theme: &Theme,
) {
    if prd.non_goals.is_empty() && screen.edit.is_none() {
        f.render_widget(
            Paragraph::new(HINT_NON_GOALS)
                .style(Style::default().fg(theme.text_secondary))
                .block(block),
            area,
        );
        return;
    }

    let mut items: Vec<ListItem> = prd
        .non_goals
        .iter()
        .enumerate()
        .map(|(i, ng)| {
            let selected = i == screen.non_goal_cursor;
            let style = selection_style(theme, selected, theme.text_primary);
            ListItem::new(Line::from(vec![
                Span::styled("  ", style),
                Span::styled("- ", style),
                Span::styled(ng.clone(), style),
            ]))
        })
        .collect();

    if let Some(EditTarget::NewNonGoal { buffer }) = &screen.edit {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("  + {}_", buffer.text()),
            Style::default()
                .fg(theme.accent_warning)
                .add_modifier(Modifier::BOLD),
        ))));
    }

    f.render_widget(List::new(items).block(block), area);
}

fn draw_current_state(f: &mut Frame, area: Rect, block: Block<'_>, prd: &Prd, theme: &Theme) {
    let cs = &prd.current_state;
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        format!(
            "Issues: {} closed / {} total ({:.0}% complete)",
            cs.closed_issues,
            cs.total_issues(),
            cs.completion_ratio() * 100.0
        ),
        Style::default().fg(theme.text_primary),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "Milestones: {} closed / {} open",
            cs.closed_milestones, cs.open_milestones
        ),
        Style::default().fg(theme.text_primary),
    )));
    if !cs.top_blockers.is_empty() {
        let blockers = cs
            .top_blockers
            .iter()
            .map(|n| format!("#{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(Line::from(Span::styled(
            format!("Top blockers: {blockers}"),
            Style::default().fg(theme.accent_warning),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press [y] to refresh from GitHub",
        Style::default().fg(theme.text_secondary),
    )));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_stakeholders(f: &mut Frame, area: Rect, block: Block<'_>, prd: &Prd, theme: &Theme) {
    if prd.stakeholders.is_empty() {
        f.render_widget(
            Paragraph::new(HINT_STAKEHOLDERS)
                .style(Style::default().fg(theme.text_secondary))
                .block(block),
            area,
        );
        return;
    }
    let items: Vec<ListItem> = prd
        .stakeholders
        .iter()
        .map(|s| {
            ListItem::new(Line::from(Span::styled(
                format!("• {} — {}", s.name, s.role),
                Style::default().fg(theme.text_primary),
            )))
        })
        .collect();
    f.render_widget(List::new(items).block(block), area);
}

fn draw_timeline(f: &mut Frame, area: Rect, block: Block<'_>, prd: &Prd, theme: &Theme) {
    if prd.timeline.is_empty() {
        f.render_widget(
            Paragraph::new(HINT_TIMELINE)
                .style(Style::default().fg(theme.text_secondary))
                .block(block),
            area,
        );
        return;
    }
    let items: Vec<ListItem> = prd
        .timeline
        .iter()
        .map(|tm| {
            let target = tm
                .target_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "unscheduled".into());
            let status_label = match tm.status {
                TimelineStatus::Planned => "planned",
                TimelineStatus::InProgress => "in-progress",
                TimelineStatus::Completed => "completed",
                TimelineStatus::Cancelled => "cancelled",
            };
            let color = match tm.status {
                TimelineStatus::Completed => theme.accent_success,
                TimelineStatus::InProgress => theme.accent_info,
                TimelineStatus::Cancelled => theme.text_secondary,
                TimelineStatus::Planned => theme.text_primary,
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "• {} ({target}, {status_label}) — {:.0}%",
                    tm.name,
                    tm.progress * 100.0
                ),
                Style::default().fg(color),
            )))
        })
        .collect();
    f.render_widget(List::new(items).block(block), area);
}

fn draw_hints(f: &mut Frame, area: Rect, screen: &PrdScreen, theme: &Theme) {
    let hint = if screen.reset_confirm.is_some() {
        "Type reset, then ⏎ to delete the local PRD (a .bak is written first)  ·  Esc cancels"
    } else if let Some(armed) = screen.export_confirm.as_ref() {
        if matches!(armed.state(), ArmedState::Armed(_)) {
            "⏎ again within 3s overwrites PRD.md  ·  any other key cancels"
        } else {
            "⏎ to arm the PRD.md overwrite  ·  any other key cancels"
        }
    } else if screen.pending_delete {
        "⚠ Press [d] again to CONFIRM delete  ·  any other key cancels"
    } else if screen.edit.is_some() {
        "[Enter] save  [Esc] cancel  type to fill"
    } else {
        match screen.focus {
            PrdSection::Goals => {
                "[Tab] pane  [j/k] move  [n] new goal  [Space] done  [d] delete  [s] save  [e] export  [y] sync  [o] explore  [R] reset  [Esc] back"
            }
            PrdSection::NonGoals => {
                "[Tab] pane  [j/k] move  [n] new non-goal  [d] delete  [s] save  [e] export  [y] sync  [o] explore  [R] reset  [Esc] back"
            }
            _ => {
                "[Tab] pane  [j/k] section  [s] save  [e] export  [y] sync  [o] explore  [R] reset  [Esc] back"
            }
        }
    };
    let hint = fit_hints(hint, area.width.saturating_sub(2) as usize);
    f.render_widget(
        Paragraph::new(hint)
            .style(Style::default().fg(theme.text_secondary))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.text_secondary)),
            ),
        area,
    );
}

fn selection_style(theme: &Theme, selected: bool, default_fg: ratatui::style::Color) -> Style {
    if selected {
        Style::default()
            .fg(theme.selection_fg)
            .bg(theme.selection_bg)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default().fg(default_fg)
    }
}
