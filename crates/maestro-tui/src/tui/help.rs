use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::KeyBindingGroup;
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

/// State for the full-screen help overlay.
pub struct HelpOverlayState {
    pub scroll: u16,
    pub search_query: String,
    pub search_active: bool,
}

impl HelpOverlayState {
    pub fn new() -> Self {
        Self {
            scroll: 0,
            search_query: String::new(),
            search_active: false,
        }
    }

    pub fn scroll_down(&mut self) {
        self.scroll = self.scroll.saturating_add(1);
    }

    pub fn scroll_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(1);
    }

    pub fn page_down(&mut self) {
        self.scroll = self.scroll.saturating_add(10);
    }

    pub fn page_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(10);
    }

    pub fn toggle_search(&mut self) {
        self.search_active = !self.search_active;
    }

    pub fn clear_search(&mut self) {
        self.search_query.clear();
        self.search_active = false;
    }

    pub fn push_char(&mut self, c: char) {
        self.search_query.push(c);
    }

    pub fn pop_char(&mut self) {
        self.search_query.pop();
    }
}

impl Default for HelpOverlayState {
    fn default() -> Self {
        Self::new()
    }
}

/// Filter keybinding groups by a search query (case-insensitive).
/// Returns only groups that have matching bindings, with non-matching bindings removed.
pub fn filter_bindings(groups: &[KeyBindingGroup], query: &str) -> Vec<KeyBindingGroup> {
    if query.is_empty() {
        return groups.to_vec();
    }
    let query_lower = query.to_lowercase();
    groups
        .iter()
        .filter_map(|group| {
            let matching: Vec<_> = group
                .bindings
                .iter()
                .filter(|b| {
                    b.key.to_lowercase().contains(&query_lower)
                        || b.description.to_lowercase().contains(&query_lower)
                })
                .cloned()
                .collect();
            if matching.is_empty() {
                None
            } else {
                Some(KeyBindingGroup {
                    title: group.title,
                    bindings: matching,
                })
            }
        })
        .collect()
}

/// The groups Help draws (#1398): a Global row is left out when the
/// screen's own rows name one of its keys, because the screen takes that
/// key first (`Tab` cycles the view on Overview, not "next panel").
pub fn shown_groups(groups: &[KeyBindingGroup]) -> Vec<KeyBindingGroup> {
    // Titles of the registry-built groups (`registry_help.rs`).
    const REGISTRY_GROUPS: [&str; 2] = ["This screen", "Tabs"];
    let globals = crate::tui::navigation::keymap::global_keybindings();
    let is_global = |g: &KeyBindingGroup| globals.iter().any(|x| x.title == g.title);
    let is_registry = |g: &KeyBindingGroup| REGISTRY_GROUPS.contains(&g.title);
    let keys_of = |keep: &dyn Fn(&KeyBindingGroup) -> bool| -> Vec<String> {
        groups
            .iter()
            .filter(|g| keep(g))
            .flat_map(|g| &g.bindings)
            .flat_map(|b| key_tokens(b.key))
            .map(chord_name)
            .collect()
    };
    // A Global row yields to any key another group names; a registry row
    // yields to a key the screen's own list names (one meaning per key).
    let any_screen = keys_of(&|g| !is_global(g));
    let own_screen = keys_of(&|g| !is_global(g) && !is_registry(g));
    groups
        .iter()
        .map(|g| {
            let mut g = g.clone();
            let taken = if is_global(&g) {
                &any_screen
            } else if is_registry(&g) {
                &own_screen
            } else {
                return g;
            };
            g.bindings.retain(|b| {
                !key_tokens(b.key)
                    .map(chord_name)
                    .any(|k| taken.contains(&k))
            });
            g
        })
        .collect()
}

/// `Ctrl+s` and `⌃S` name one key: the screen's own lists spell it the
/// first way, the registry the second.
fn chord_name(key: &str) -> String {
    match key.strip_prefix("Ctrl+") {
        Some(rest) => format!("⌃{}", rest.to_uppercase()),
        None => key.to_string(),
    }
}

/// The single keys a Help row names: `t / F5` → `t`, `F5`; `j/Down` →
/// `j`, `Down`. `Shift+Up/Down` and `/` stay whole.
fn key_tokens(key: &str) -> impl Iterator<Item = &str> {
    key.split(" / ").flat_map(|k| {
        let pair = k.len() > 1 && !k.contains('+') && k.contains('/');
        k.split(if pair { '/' } else { '\0' })
    })
}

/// Draws the Help overlay. The scroll is clamped to the content end and
/// written back into `state`, so `k` moves up at once after an overscroll.
pub fn draw_help_overlay_with_search(
    f: &mut Frame,
    area: Rect,
    mode_km: &crate::tui::navigation::keymap::ModeKeyMap,
    input_mode: InputMode,
    state: &mut HelpOverlayState,
    theme: &Theme,
) {
    let popup = centered_rect(90, 90, area);

    f.render_widget(Clear, popup);

    let block = theme
        .styled_block("Help", false)
        .border_style(Style::default().fg(theme.accent_info));
    let inner = block.inner(popup);
    let search_query = state.search_query.as_str();
    let shown = shown_groups(&mode_km.help_groups);
    let groups = filter_bindings(&shown, search_query);
    let key_col = key_column_width(&shown, inner.width);

    let title = format!("Help — {} Mode", mode_km.mode_label);
    let mut help_text = vec![
        Line::from(vec![Span::styled(
            title,
            Style::default()
                .fg(theme.accent_info)
                .add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        // Show current input mode
        Line::from(vec![
            Span::styled("  Mode: ", Style::default().fg(theme.text_secondary)),
            Span::styled(
                match input_mode {
                    InputMode::Normal => "Normal",
                    InputMode::Insert => "Insert",
                },
                Style::default()
                    .fg(theme.accent_warning)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
    ];

    // Show search bar if query is active
    if !search_query.is_empty() {
        help_text.push(Line::from(vec![
            Span::styled("  Search: ", Style::default().fg(theme.accent_info)),
            Span::styled(
                search_query,
                Style::default()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
        help_text.push(Line::from(""));
    }

    // #1690: a query that matches nothing must not leave a silent list —
    // say so, and say Help only lists the current mode's keys.
    if groups.is_empty() {
        help_text.push(Line::from(vec![Span::styled(
            format!(
                "  No match for \"{search_query}\" in {} help",
                mode_km.mode_label
            ),
            Style::default().fg(theme.text_secondary),
        )]));
        help_text.push(Line::from(vec![Span::styled(
            "  (search covers the current mode's keys only)",
            Style::default().fg(theme.text_secondary),
        )]));
    }

    render_binding_groups(&mut help_text, &groups, key_col, theme);

    // Footer with controls
    help_text.push(Line::from(vec![
        Span::styled("[j/k]", Style::default().fg(theme.accent_success)),
        Span::raw(" Scroll  "),
        Span::styled("[/]", Style::default().fg(theme.accent_success)),
        Span::raw(" Search  "),
        Span::styled("[?/F1/Esc]", Style::default().fg(theme.accent_success)),
        Span::raw(" Close"),
    ]));

    let paragraph = Paragraph::new(help_text).wrap(Wrap { trim: false });
    // ponytail: `line_count` (ratatui feature `unstable-rendered-line-info`)
    // counts rows with the same word wrap the draw uses; Help rows do wrap
    // at 80 columns. See docs/design-system/decisions.md (#1397).
    let rows = paragraph.line_count(inner.width);
    let max_scroll = rows.saturating_sub(usize::from(inner.height));
    state.scroll = state
        .scroll
        .min(u16::try_from(max_scroll).unwrap_or(u16::MAX));

    f.render_widget(paragraph.block(block).scroll((state.scroll, 0)), popup);
}

/// Key column width for one mode: the longest key + 2, capped at a third
/// of the inner width. Keys longer than the cap get a single space.
fn key_column_width(groups: &[KeyBindingGroup], inner_width: u16) -> usize {
    let longest = groups
        .iter()
        .flat_map(|g| &g.bindings)
        .map(|b| b.key.width())
        .max()
        .unwrap_or(0);
    (longest + 2).min(usize::from(inner_width / 3))
}

fn section_header<'a>(title: &'a str, theme: &Theme) -> Line<'a> {
    Line::from(vec![Span::styled(
        format!("  {}", title),
        Style::default()
            .fg(theme.accent_warning)
            .add_modifier(Modifier::BOLD),
    )])
}

fn key_line<'a>(key: &'a str, desc: &'a str, key_col: usize, theme: &Theme) -> Line<'a> {
    let gap = key_col.saturating_sub(key.width()).max(1);
    Line::from(vec![
        Span::raw("    "),
        Span::styled(
            format!("{key}{}", " ".repeat(gap)),
            Style::default()
                .fg(theme.accent_success)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(desc, Style::default().fg(theme.text_primary)),
    ])
}

fn render_binding_groups<'a>(
    lines: &mut Vec<Line<'a>>,
    groups: &'a [KeyBindingGroup],
    key_col: usize,
    theme: &Theme,
) {
    for group in groups {
        lines.push(section_header(group.title, theme));
        for binding in &group.bindings {
            lines.push(key_line(binding.key, binding.description, key_col, theme));
        }
        lines.push(Line::from(""));
    }
}

/// Create a centered rectangle within the given area.
pub(crate) fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "help_registry_tests.rs"]
mod registry_tests;

#[cfg(test)]
#[path = "help_all_modes.rs"]
mod all_modes;
