use crate::flags::FlagSource;
use crate::tui::icons::{self, IconId};
use crate::tui::screens::sanitize_for_terminal;
use crate::tui::theme::Theme;
use crate::tui::widgets::WidgetKind;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::{CAVEMAN_LABEL, SettingsScreen, SettingsTab, caveman_row};

/// Returns the formatted single-line message for a flash slot if the slot is
/// non-empty and within the 5-second visibility window.
fn active_flash_message(slot: &Option<(String, std::time::Instant)>) -> Option<String> {
    slot.as_ref()
        .filter(|(_, t)| t.elapsed().as_secs() < 5)
        .map(|(m, _)| {
            let first = m.lines().next().unwrap_or(m);
            crate::tui::ui::truncate_str(&sanitize_for_terminal(first), 80).into_owned()
        })
}

fn focused_row_style(theme: &Theme) -> Style {
    Style::default()
        .fg(theme.selection_fg)
        .bg(theme.selection_bg)
        .add_modifier(Modifier::BOLD | Modifier::REVERSED)
}

/// The line under a schema row: `label · default X · help` (#1278).
/// Only drawn when the row has no validation line, which takes that slot.
fn draw_schema_help(
    f: &mut Frame,
    row: Rect,
    schema: &crate::config::schema::FieldSchema,
    danger: bool,
    theme: &Theme,
) {
    let help_area = Rect {
        y: row.y + 1,
        height: 1,
        ..row
    };
    if help_area.height == 0 || row.height < 2 {
        return;
    }
    // ▲ marks a danger row (#1278).
    let marker = if danger { "▲ " } else { "  " };
    let mut text = format!("{marker}{}", schema.label);
    if let Some(default) = default_text(schema.default) {
        text.push_str(&format!(" · default {default}"));
    }
    if !schema.help.is_empty() {
        text.push_str(&format!(" · {}", schema.help));
    }
    let line = Line::from(Span::styled(text, Style::default().fg(theme.text_muted)));
    // #1688: a help line wider than the row ends with `…`.
    let line = crate::tui::ds::fit::ellipsize_line(line, help_area.width as usize);
    f.render_widget(Paragraph::new(line), help_area);
}

/// The default as the user reads it. `None` for markers with no value.
fn default_text(default: crate::config::schema::DefaultValue) -> Option<String> {
    use crate::config::schema::DefaultValue;
    match default {
        DefaultValue::Bool(b) => Some(b.to_string()),
        DefaultValue::Int(i) => Some(i.to_string()),
        DefaultValue::Float(v) => Some(v.to_string()),
        DefaultValue::Str("") => Some("\"\"".to_string()),
        DefaultValue::Str(s) => Some(s.to_string()),
        DefaultValue::StrList([]) => Some("[]".to_string()),
        DefaultValue::StrList(items) => Some(items.join(", ")),
        DefaultValue::Empty | DefaultValue::Nested => None,
        // The enum is non-exhaustive: a new variant shows no default until it is named here.
        _ => None,
    }
}

/// The Ctrl+S review body: the diff with `-` and `+` lines, the armed bar,
/// and the keys (#1278).
fn draw_save_review(
    f: &mut Frame,
    body: Rect,
    keys: Rect,
    review: &super::types::SaveReview,
    path: &str,
    theme: &Theme,
) {
    use crate::tui::screens::milestone_health::diff::DiffLine;
    use crate::tui::widgets::armed_bar::ArmedBar;
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(2)])
        .split(body);
    let mut lines: Vec<Line> = Vec::new();
    if review.truncated {
        lines.push(Line::from(Span::styled(
            "  diff shows the first 500 lines only",
            Style::default().fg(theme.accent_warning),
        )));
    }
    for line in &review.lines {
        let (text, color) = match line {
            DiffLine::Same(s) => (format!("  {s}"), theme.text_muted),
            DiffLine::Removed(s) => (format!("- {s}"), theme.accent_error),
            DiffLine::Added(s) => (format!("+ {s}"), theme.accent_success),
        };
        lines.push(Line::from(Span::styled(
            sanitize_for_terminal(&text),
            Style::default().fg(color),
        )));
    }
    f.render_widget(Paragraph::new(lines), parts[0]);
    let what = format!("write the changes above to {path}");
    ArmedBar::new(&review.armed, &what, std::time::Instant::now()).render(f, parts[1], theme);
    let hint = "⏎ arm · ⏎ again to save · Esc back to editing";
    f.render_widget(
        Paragraph::new(Span::styled(hint, Style::default().fg(theme.text_muted))),
        keys,
    );
}

fn render_focused_row_bg(f: &mut Frame, area: Rect, theme: &Theme) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    f.render_widget(Paragraph::new("").style(focused_row_style(theme)), area);
}

impl SettingsScreen {
    fn draw_sidebar(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        // Layout:
        //   Line 0: search input  (always visible)
        //   Line 1: thin separator
        //   Lines 2+: alphabetical tab list, filtered by search
        if area.height < 3 {
            return;
        }
        let search_area = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };
        let sep_area = Rect {
            x: area.x,
            y: area.y + 1,
            width: area.width,
            height: 1,
        };
        let tabs_area = Rect {
            x: area.x,
            y: area.y + 2,
            width: area.width,
            height: area.height - 2,
        };

        // Search input.
        let prefix_style = Style::default().fg(theme.text_muted);
        let query_style = if self.sidebar_search_active {
            Style::default()
                .fg(theme.accent_info)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text_secondary)
        };
        let mut search_spans: Vec<Span> = Vec::with_capacity(4);
        search_spans.push(Span::styled("Search: ", prefix_style));
        if self.sidebar_search.is_empty() && !self.sidebar_search_active {
            // Hint when idle and empty.
            search_spans.push(Span::styled(
                "press /",
                Style::default()
                    .fg(theme.text_muted)
                    .add_modifier(Modifier::DIM),
            ));
        } else {
            search_spans.push(Span::styled(self.sidebar_search.clone(), query_style));
            if self.sidebar_search_active {
                // Visible cursor block at end of input.
                search_spans.push(Span::styled(
                    "_",
                    Style::default()
                        .fg(theme.accent_info)
                        .add_modifier(Modifier::REVERSED),
                ));
            }
        }
        f.render_widget(Paragraph::new(Line::from(search_spans)), search_area);

        let sep_text = "─".repeat(area.width as usize);
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                sep_text,
                Style::default().fg(theme.border_inactive),
            ))),
            sep_area,
        );

        // Filtered tab list.
        let visible = self.sidebar_visible_indices();
        if visible.is_empty() {
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    "no match",
                    Style::default()
                        .fg(theme.text_muted)
                        .add_modifier(Modifier::ITALIC),
                ))),
                tabs_area,
            );
            return;
        }

        // Render each tab as its own row so the active row can be painted
        // with a filled background (selection_bg) for clearer focus
        // affordance — `> ` prefix alone reads as a glyph, not a state.
        for (i, tab_idx) in visible.iter().enumerate() {
            if i as u16 >= tabs_area.height {
                break;
            }
            let tab = SettingsTab::ALL[*tab_idx];
            let is_active = *tab_idx == self.active_tab;
            let row_area = Rect {
                x: tabs_area.x,
                y: tabs_area.y + i as u16,
                width: tabs_area.width,
                height: 1,
            };
            if is_active {
                render_focused_row_bg(f, row_area, theme);
            }
            let (prefix, style) = if is_active {
                (
                    "▸ ",
                    Style::default()
                        .fg(theme.selection_fg)
                        .bg(theme.selection_bg)
                        .add_modifier(Modifier::BOLD | Modifier::REVERSED),
                )
            } else {
                ("  ", Style::default().fg(theme.text_secondary))
            };
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(prefix, style),
                    Span::styled(tab.label(), style),
                ])),
                row_area,
            );
        }
    }

    fn field_height(
        &self,
        tab: usize,
        field_idx: usize,
        role_override_lookup: &std::collections::HashMap<
            String,
            crate::tui::screens::settings::validation::ValidationFeedback,
        >,
    ) -> u16 {
        if let Some(field) = self
            .fields_per_tab
            .get(tab)
            .and_then(|fs| fs.get(field_idx))
        {
            match &field.widget {
                // Dynamic-cardinality widgets render a flat header + sub-tab
                // strip + per-entry field group (Map) or a row table (Rows).
                // One row is not enough — give them the height to display
                // the empty state hint or a full entry group.
                WidgetKind::DynamicMap(w) => {
                    // Pass the lookup so a nested role-override sub-
                    // field with a pending warning is counted as 2
                    // lines instead of 1 (#909).
                    w.desired_height_with_warnings(role_override_lookup).max(7)
                }
                WidgetKind::DynamicRows(_) => 8,
                _ => {
                    if self
                        .feedback_for(tab, field_idx)
                        .is_some_and(|fb| !fb.message.is_empty())
                    {
                        2
                    } else if field.schema.is_some() {
                        // Schema rows add a help line under the control.
                        2
                    } else {
                        1
                    }
                }
            }
        } else {
            1
        }
    }

    fn draw_fields(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let visible_height = area.height;
        let field_count = self.field_count();
        let field_index = self.field_index;
        let tab = self.active_tab;

        // #909 — built once per render and threaded into both
        // `field_height` and the per-field draw call so the nested
        // role_overrides editor surfaces soft warnings inline.
        let role_override_lookup = self.build_role_override_lookup();

        // Compute cumulative heights to determine scroll position
        let field_heights: Vec<u16> = (0..field_count)
            .map(|i| self.field_height(tab, i, &role_override_lookup))
            .collect();

        // Adjust scroll so the focused field is visible
        if field_index < self.scroll_offset {
            self.scroll_offset = field_index;
        }
        // Scroll down if focused is below viewport
        loop {
            let mut y: u16 = 0;
            for i in self.scroll_offset..=field_index.min(field_count.saturating_sub(1)) {
                y += field_heights.get(i).copied().unwrap_or(1);
            }
            if y > visible_height && self.scroll_offset < field_index {
                self.scroll_offset += 1;
            } else {
                break;
            }
        }

        let scroll_offset = self.scroll_offset;
        let active_tab = self.active_tab();
        let caveman_state = &self.caveman_state;
        let fields = &self.fields_per_tab[tab];
        let mut y_offset: u16 = 0;
        for (field_idx, field) in fields.iter().enumerate().skip(scroll_offset) {
            let h = field_heights.get(field_idx).copied().unwrap_or(1);
            if y_offset + h > visible_height {
                break;
            }
            let focused = field_idx == field_index;
            let field_area = Rect {
                x: area.x,
                y: area.y + y_offset,
                width: area.width,
                height: h,
            };
            // Single-line scalar fields get an orange filled focus row.
            // Multi-line widgets (DynamicMap, DynamicRows) render their own
            // focus chrome via the `focused` arg below — painting a height-1
            // strip on top of them produces a stray orange stripe.
            if focused && h == 1 {
                render_focused_row_bg(
                    f,
                    Rect {
                        height: 1,
                        ..field_area
                    },
                    theme,
                );
            }
            if active_tab == SettingsTab::Advanced && field.widget.label() == CAVEMAN_LABEL {
                caveman_row::render_caveman_row(f, field_area, caveman_state, focused, theme);
            } else if let WidgetKind::DynamicMap(dm) = &field.widget {
                dm.draw_with_warnings(f, field_area, theme, focused, &role_override_lookup);
            } else {
                let validation = self.feedback_for(tab, field_idx).cloned();
                field
                    .widget
                    .draw(f, field_area, theme, focused, validation.as_ref());
                if let Some(schema) = field.schema.filter(|_| validation.is_none()) {
                    let danger = active_tab == SettingsTab::GitHub && schema.key == "auto_merge";
                    draw_schema_help(f, field_area, schema, danger, theme);
                }
            }
            y_offset += h;
        }
    }

    fn draw_feature_flags(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let flags = self.feature_flags.all_with_source();

        // Header row
        let header_style = Style::default()
            .fg(theme.text_secondary)
            .add_modifier(Modifier::BOLD);
        let header = Line::from(vec![
            Span::styled(format!("  {:<22}", "Flag"), header_style),
            Span::styled(format!("{:<10}", "State"), header_style),
            Span::styled(format!("{:<12}", "Source"), header_style),
            Span::styled("Description", header_style),
        ]);
        if area.height > 0 {
            f.render_widget(Paragraph::new(header), Rect { height: 1, ..area });
        }

        let data_area = Rect {
            y: area.y + 1,
            height: area.height.saturating_sub(1),
            ..area
        };

        for (i, (flag, enabled, source)) in flags.iter().enumerate() {
            if i >= data_area.height as usize {
                break;
            }
            let focused = i == self.flags_selected;
            let (state_label, state_style) = if focused {
                let label = if *enabled { "+ ON " } else { "- OFF" };
                (label, focused_row_style(theme))
            } else if *enabled {
                ("+ ON ", Style::default().fg(theme.accent_success))
            } else {
                ("- OFF", Style::default().fg(theme.text_muted))
            };
            let source_label = match source {
                FlagSource::Default => "default",
                FlagSource::Config => "config",
                FlagSource::Cli => "CLI",
            };
            let row_style = if focused {
                focused_row_style(theme)
            } else if *enabled {
                Style::default().fg(theme.text_primary)
            } else {
                Style::default().fg(theme.text_muted)
            };
            let prefix = if focused {
                format!("{} ", icons::get(IconId::Selector))
            } else {
                "  ".to_string()
            };

            let line = Line::from(vec![
                Span::styled(format!("{}{:<22}", prefix, flag.name()), row_style),
                Span::styled(format!("{:<10}", state_label), state_style),
                Span::styled(format!("{:<12}", source_label), row_style),
                Span::styled(flag.description(), row_style),
            ]);
            let row_area = Rect {
                y: data_area.y + i as u16,
                height: 1,
                ..data_area
            };
            if focused {
                render_focused_row_bg(f, row_area, theme);
            }
            f.render_widget(Paragraph::new(line), row_area);
        }
    }

    pub(super) fn draw_screen(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let error_msg = active_flash_message(&self.save_error_flash);
        let caveman_msg = active_flash_message(&self.caveman_status_flash);
        let error_title;
        let caveman_title;
        let saved_with_warnings_title;
        let (title, title_color) = if let Some(msg) = error_msg {
            error_title = format!(" Settings [Save failed: {}] ", msg);
            (error_title.as_str(), theme.accent_error)
        } else if let Some(msg) = caveman_msg {
            caveman_title = format!(" Settings [{}] ", msg);
            (caveman_title.as_str(), theme.accent_success)
        } else if self.has_validation_errors() {
            (" Settings [Errors] ", theme.accent_error)
        } else if self.is_dirty() {
            (" Settings [Modified] ", theme.accent_success)
        } else if self.save_flash.is_some_and(|t| t.elapsed().as_secs() < 2) {
            // #908 — when soft role-override warnings were collected on
            // the most recent Save, surface them in the title so the
            // user knows the file was written despite unresolved refs.
            // Sanitize + clamp the user-controlled portion (team_id /
            // role_id come from on-disk TOML) to match the
            // `active_flash_message` contract on the same widget.
            if let Some(summary) = self.role_override_warnings_summary() {
                let safe = crate::tui::screens::sanitize_for_terminal(&summary);
                let clamped = crate::tui::ui::truncate_str(&safe, 80);
                saved_with_warnings_title = format!(" Settings [Saved · {clamped}] ");
                (saved_with_warnings_title.as_str(), theme.accent_warning)
            } else {
                (" Settings [Saved] ", theme.accent_success)
            }
        } else {
            (" Settings ", theme.accent_success)
        };

        let block = theme
            .styled_block(title, false)
            .border_style(Style::default().fg(title_color));
        let inner = block.inner(area);
        f.render_widget(block, area);

        if inner.height < 4 || inner.width < 20 {
            return;
        }

        let vertical = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),    // sidebar + content
                Constraint::Length(1), // keybinds
            ])
            .split(inner);

        if let Some(review) = &self.save_review {
            let path = self
                .config_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            draw_save_review(f, vertical[0], vertical[1], review, &path, theme);
            return;
        }
        if let Some(confirm) = &self.auto_merge_confirm {
            confirm.render(f, vertical[0], theme);
            return;
        }

        // Sidebar (left) | vertical separator | content (right).
        // Sidebar width = longest label + 4 (prefix + breathing room),
        // clamped to a reasonable upper bound. 18 covers "Notifications"
        // (13 chars) + 2-char prefix + 3-char gutter.
        let sidebar_width: u16 = 18;
        let horizontal = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(sidebar_width),
                Constraint::Length(1), // vertical separator
                Constraint::Min(1),    // content
            ])
            .split(vertical[0]);

        self.draw_sidebar(f, horizontal[0], theme);

        let sep_col = "│".repeat(horizontal[1].height as usize);
        f.render_widget(
            Paragraph::new(
                sep_col
                    .chars()
                    .map(|c| {
                        Line::from(Span::styled(
                            c.to_string(),
                            Style::default().fg(theme.border_inactive),
                        ))
                    })
                    .collect::<Vec<_>>(),
            ),
            horizontal[1],
        );

        if self.active_tab() == SettingsTab::Flags {
            self.draw_feature_flags(f, horizontal[2], theme);
        } else {
            self.draw_fields(f, horizontal[2], theme);
        }

        if self.confirm_discard {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        "Unsaved changes. Discard? ",
                        Style::default()
                            .fg(theme.accent_warning)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("(y/n)", Style::default().fg(theme.text_secondary)),
                ])),
                vertical[1],
            );
        }
    }

    /// Footer hints for the active tab and field (#1258).
    pub(super) fn footer_hints_impl(&self) -> Vec<(&'static str, &'static str)> {
        if self.active_tab() == SettingsTab::Flags {
            return vec![("Tab", "Tab"), ("↑/↓", "Navigate"), ("Esc", "Back")];
        }
        let edit_hints: &'static [(&'static str, &'static str)] = self
            .current_fields()
            .get(self.field_index)
            .map(|field| field.widget.edit_hint())
            .unwrap_or(&[]);
        let mut entries = Vec::with_capacity(4 + edit_hints.len());
        entries.push(("Tab", "Tab"));
        entries.push(("↑/↓", "Field"));
        entries.extend(edit_hints.iter().copied());
        entries.push(("Ctrl+s", "Save"));
        entries.push(("Esc", "Back"));
        entries
    }
}
