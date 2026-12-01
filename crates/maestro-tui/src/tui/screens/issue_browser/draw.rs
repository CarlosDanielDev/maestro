use super::query::IssueQuery;
use super::{FilterMode, IssueBrowserScreen};
use crate::tui::screens::ScreenAction;
use crate::tui::screens::issue_browser::list::ListLine;
use crate::tui::theme::Theme;
use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
};

impl IssueBrowserScreen {
    pub(super) fn draw_impl(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        use crate::config::LayoutMode;

        let preview_pct = self.layout.preview_ratio.clamp(10, 90) as u16;

        match self.layout.mode {
            LayoutMode::Vertical => {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Percentage(100 - preview_pct),
                        Constraint::Percentage(preview_pct),
                    ])
                    .split(area);
                self.draw_issue_list(f, chunks[0], theme);
                self.draw_preview(f, chunks[1], theme);
            }
            LayoutMode::Horizontal => {
                let chunks = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Percentage(100 - preview_pct),
                        Constraint::Percentage(preview_pct),
                    ])
                    .split(area);
                self.draw_issue_list(f, chunks[0], theme);
                self.draw_preview(f, chunks[1], theme);
            }
        }
    }

    /// Footer hints: the launch dialog's while it is open, else the list's
    /// (#1258).
    pub(super) fn footer_hints_impl(&self) -> Vec<(&'static str, &'static str)> {
        match self.launch_dialog.as_ref() {
            Some(dialog) => dialog.footer_hints(),
            None => vec![
                ("Tab", "Switch pane"),
                ("Enter", "Run"),
                ("Space", "Select"),
                ("/", "Filter"),
                ("Esc", "Back"),
            ],
        }
    }

    pub fn set_milestone_filter(&mut self, milestone: Option<u64>) {
        self.milestone_filter = milestone;
        self.reapply_filters();
    }

    /// Keep the selected row on screen. `scroll_offset` counts list lines,
    /// group headers included (#1268).
    pub(super) fn sync_scroll(&mut self) {
        let line = self
            .list_lines()
            .iter()
            .position(|l| matches!(l, ListLine::Issue(i) if *i == self.selected))
            .unwrap_or(0);
        if line < self.scroll_offset {
            self.scroll_offset = line;
        } else if line >= self.scroll_offset + self.last_visible_height {
            self.scroll_offset = line - self.last_visible_height + 1;
        }
    }

    pub(super) fn handle_filter_input(&mut self, code: KeyCode) -> ScreenAction {
        match code {
            KeyCode::Esc => {
                self.filter_text.clear();
                self.filter_mode = FilterMode::None;
                self.reapply_filters();
            }
            KeyCode::Backspace => {
                self.filter_text.pop();
                self.reapply_filters();
            }
            KeyCode::Char(c) if self.filter_text.len() < 256 => {
                self.filter_text.push(c);
                self.reapply_filters();
            }
            KeyCode::Enter => {
                self.filter_mode = FilterMode::None;
            }
            _ => {}
        }
        ScreenAction::None
    }

    pub(super) fn handle_enter(&mut self) -> ScreenAction {
        if self.filtered_indices.is_empty() {
            return ScreenAction::None;
        }

        // If multi-select is active, open the dialog with all selected issues
        if !self.selected_set.is_empty() {
            let selected_issues: Vec<(u64, String)> = self
                .issues
                .iter()
                .filter(|i| self.selected_set.contains(&i.number))
                .map(|i| (i.number, i.title.clone()))
                .collect();
            self.open_dialog(selected_issues);
            return ScreenAction::None;
        }

        // Single issue: ask the dispatch to resume an active interaction
        // session (skip the dialog) or open the launch dialog. The browser
        // can't see the session pool, so the dispatch decides (#738).
        if let Some(&idx) = self.filtered_indices.get(self.selected) {
            return ScreenAction::ResumeOrLaunchIssue {
                issue_number: self.issues[idx].number,
            };
        }

        ScreenAction::None
    }

    /// Open the single-issue launch dialog for the current selection. Called
    /// by the dispatch when no active interaction session exists for the
    /// issue (the resume-or-launch fallback, #738).
    pub(crate) fn open_launch_overlay_for_selected(&mut self) {
        if let Some(&idx) = self.filtered_indices.get(self.selected) {
            let issue = &self.issues[idx];
            self.open_dialog(vec![(issue.number, issue.title.clone())]);
        }
    }

    pub(super) fn reapply_filters(&mut self) {
        // The `/` text is a query (#1268) in every mode but milestone, where
        // the typed number is read instead. It stays in force after Enter
        // closes the input, as it did before.
        let query = (self.filter_mode != FilterMode::Milestone)
            .then(|| IssueQuery::parse(&self.filter_text));

        // When in milestone filter mode, parse typed text as milestone number
        let typed_milestone: Option<u64> =
            if self.filter_mode == FilterMode::Milestone && !self.filter_text.is_empty() {
                self.filter_text.trim().parse::<u64>().ok()
            } else {
                None
            };

        self.filtered_indices = self
            .issues
            .iter()
            .enumerate()
            .filter(|(_, issue)| {
                // Programmatic milestone filter (set via set_milestone_filter)
                if let Some(ms) = self.milestone_filter
                    && issue.milestone != Some(ms)
                {
                    return false;
                }
                // Typed milestone filter (user pressed 'm' and typed a number)
                if self.filter_mode == FilterMode::Milestone && !self.filter_text.is_empty() {
                    return match typed_milestone {
                        Some(ms) => issue.milestone == Some(ms),
                        None => false, // non-numeric text matches nothing
                    };
                }
                if let Some(query) = &query
                    && !query.matches(issue)
                {
                    return false;
                }
                true
            })
            .map(|(idx, _)| idx)
            .collect();

        // Milestone groups (#1268): rows of one milestone are contiguous, in
        // milestone order, with no-milestone last. The sort is stable, so the
        // order from GitHub holds inside a group.
        self.filtered_indices.sort_by_key(|&idx| {
            (
                self.issues[idx].milestone.is_none(),
                self.issues[idx].milestone,
            )
        });

        // Clamp cursor
        if self.filtered_indices.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered_indices.len() {
            self.selected = self.filtered_indices.len() - 1;
        }
    }
}
