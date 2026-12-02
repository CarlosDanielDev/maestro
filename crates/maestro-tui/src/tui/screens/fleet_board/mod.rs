//! Fleet board: one screen for maestro pool sessions and external Claude
//! Code transcripts machine-wide (#1067). Scans on open; no timer.

mod draw;
pub(crate) mod rows;
pub(crate) mod scan;

pub use rows::{FleetKind, FleetRow, FleetSort, FleetSource};

use super::{Screen, ScreenAction};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::screens::adopt_picker::{confirms_adopt, is_live_at, repo_name};
use crate::tui::theme::Theme;
use crate::tui::widgets::input::{Input, InputConfig};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{Frame, layout::Rect};
use std::time::SystemTime;

/// One table over every maestro pool session and every transcript on the
/// machine. Filter-as-you-type over repo and title; Tab flips the sort.
pub struct FleetBoardScreen {
    rows: Vec<FleetRow>,
    /// Indices into `rows` matching `filter`, grouped by project and sorted.
    visible: Vec<usize>,
    selected: usize,
    scroll_offset: usize,
    /// The filter field: the canonical `Input`, one line.
    filter: Input,
    sort: FleetSort,
    /// The repo maestro runs in. Its project group comes first.
    current_repo: String,
    /// `Some(id)` while the background scan `id` is still streaming rows.
    scan_id: Option<u64>,
    /// Reference clock for the relative times. Injected so snapshots are
    /// deterministic; production passes `SystemTime::now()`.
    now: SystemTime,
    /// Visible list height from the last draw, for scroll sync.
    last_visible_height: usize,
    /// One-line feedback for the last refused action. Cleared by the next
    /// key, so it never goes stale.
    status: Option<String>,
    /// The adopt confirm is open for the selected external row. Only
    /// `y`/`Y` adopts; every other key cancels.
    confirm_open: bool,
    /// Quota badge per provider id (#1065), rebuilt from cached windows on
    /// every draw by the caller. Empty when quota is off, so the board
    /// renders exactly as before.
    quota_badges: std::collections::BTreeMap<String, String>,
}

impl FleetBoardScreen {
    /// Build the board over an already merged row list.
    pub fn new(rows: Vec<FleetRow>, now: SystemTime) -> Self {
        let mut screen = Self {
            rows,
            visible: Vec::new(),
            selected: 0,
            scroll_offset: 0,
            filter: Input::single_line(InputConfig::new().placeholder("repo or title")),
            sort: FleetSort::default(),
            current_repo: String::new(),
            scan_id: None,
            now,
            last_visible_height: 20,
            status: None,
            confirm_open: false,
            quota_badges: std::collections::BTreeMap::new(),
        };
        screen.reapply();
        screen
    }

    /// The repo maestro runs in: the folder name of the current directory.
    pub fn current_repo() -> String {
        repo_name(&std::env::current_dir().unwrap_or_default())
    }

    /// An empty board that waits for scan `scan_id` (#1275). Rows arrive
    /// through `apply_scan_rows`; `finish_scan` ends the scanning header.
    pub fn scanning(now: SystemTime, current_repo: &str, scan_id: u64) -> Self {
        let mut screen = Self::new(Vec::new(), now).with_current_repo(current_repo);
        screen.scan_id = Some(scan_id);
        screen
    }

    /// Put the current repo's project group first.
    pub fn with_current_repo(mut self, repo: &str) -> Self {
        self.current_repo = repo.to_string();
        self.reapply();
        self
    }

    /// Replace the rows with a fresh snapshot from scan `scan_id`. A snapshot
    /// from any other scan is dropped. The cursor stays on the row it was on,
    /// even when the new snapshot re-sorts the list.
    pub fn apply_scan_rows(&mut self, scan_id: u64, rows: Vec<FleetRow>) {
        if self.scan_id != Some(scan_id) {
            return;
        }
        let held = self.selected_row().map(|row| row.source.clone());
        self.rows = rows;
        self.reapply();
        if let Some(source) = held {
            self.select_where(|candidate| *candidate == source);
        }
    }

    /// Scan `scan_id` read every transcript. Drops the scanning header.
    pub fn finish_scan(&mut self, scan_id: u64) {
        if self.scan_id == Some(scan_id) {
            self.scan_id = None;
        }
    }

    /// Rows matching the filter, grouped by project, in the current sort order.
    pub fn filtered_rows(&self) -> Vec<&FleetRow> {
        self.visible.iter().map(|&i| &self.rows[i]).collect()
    }

    /// The row under the cursor, if any.
    pub fn selected_row(&self) -> Option<&FleetRow> {
        self.visible.get(self.selected).map(|&i| &self.rows[i])
    }

    pub fn sort(&self) -> FleetSort {
        self.sort
    }

    /// Show a refusal (or other feedback) on the board itself.
    pub fn set_status(&mut self, message: String) {
        self.status = Some(message);
    }

    /// Move the cursor to the pool row for `session_id`, if it is listed. A
    /// session the filter hides stays where the cursor is.
    pub fn select_pool_session(&mut self, session_id: uuid::Uuid) {
        self.select_where(
            |source| matches!(source, FleetSource::Pool { session_id: id } if *id == session_id),
        );
    }

    /// Move the cursor to the first visible row whose source matches.
    fn select_where(&mut self, wanted: impl Fn(&FleetSource) -> bool) {
        let position = self
            .visible
            .iter()
            .position(|&i| wanted(&self.rows[i].source));
        if let Some(position) = position {
            self.selected = position;
            self.sync_scroll();
        }
    }

    /// Replace the quota badge map (#1065). Called right before each draw so
    /// a refresh while the board is open shows up on the next frame.
    pub fn set_quota_badges(&mut self, badges: std::collections::BTreeMap<String, String>) {
        self.quota_badges = badges;
    }

    /// The feedback line currently shown, if any.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// True while the adopt confirm modal is open.
    pub fn confirm_pending(&self) -> bool {
        self.confirm_open
    }

    /// True when the selected row's transcript is inside the adopt quiet
    /// period, so the source session may still be running (#1053).
    pub(super) fn selected_is_live(&self) -> bool {
        self.selected_row()
            .and_then(|row| row.last_active)
            .is_some_and(|at| is_live_at(at, self.now))
    }

    pub(super) fn rows_is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub(super) fn selected_index(&self) -> usize {
        self.selected
    }

    pub(super) fn now(&self) -> SystemTime {
        self.now
    }

    /// Record the list height from a draw, then keep the cursor in view.
    pub(super) fn set_visible_height(&mut self, height: usize) {
        self.last_visible_height = height;
        self.sync_scroll();
    }

    fn reapply(&mut self) {
        let indices = rows::sorted_indices(&self.rows, &self.filter.text(), self.sort);
        self.visible = rows::group_by_project(&self.rows, &indices, &self.current_repo);
        self.selected = self.selected.min(self.visible.len().saturating_sub(1));
        self.sync_scroll();
    }

    fn sync_scroll(&mut self) {
        if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + self.last_visible_height {
            self.scroll_offset = self.selected - self.last_visible_height + 1;
        }
    }

    fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.sync_scroll();
    }

    fn move_down(&mut self) {
        if self.selected + 1 < self.visible.len() {
            self.selected += 1;
            self.sync_scroll();
        }
    }

    /// Enter on a pool row asks the dispatcher to open its screen. Enter on
    /// an external row never adopts: the confirm opens first, as on the
    /// Adopt picker. Only `y` adopts.
    fn activate(&mut self) -> ScreenAction {
        let Some(source) = self.selected_row().map(|r| r.source.clone()) else {
            return ScreenAction::None;
        };
        match source {
            FleetSource::Pool { session_id } => ScreenAction::OpenFleetRow { session_id },
            FleetSource::Transcript { .. } => {
                self.confirm_open = true;
                ScreenAction::None
            }
        }
    }

    /// The Adopt Session picker's action for the selected external row, with
    /// the same fields the picker sends. Shared entry point: the dispatcher
    /// runs one adopt pipeline for both screens (#1068).
    fn adopt_action(&self) -> ScreenAction {
        let Some(row) = self.selected_row() else {
            return ScreenAction::None;
        };
        let (FleetSource::Transcript { agent_session_id }, Some(cwd)) = (&row.source, &row.cwd)
        else {
            return ScreenAction::None;
        };
        ScreenAction::AdoptSession {
            agent_session_id: agent_session_id.clone(),
            cwd: cwd.clone(),
            title: (!row.title.is_empty()).then(|| row.title.clone()),
        }
    }
}

impl KeymapProvider for FleetBoardScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        vec![KeyBindingGroup {
            title: "Fleet Board",
            bindings: vec![
                KeyBinding {
                    key: "↑/↓",
                    description: "Select row",
                },
                KeyBinding {
                    key: "Type",
                    description: "Filter by repo/title",
                },
                KeyBinding {
                    key: "Tab",
                    description: "Toggle sort",
                },
                KeyBinding {
                    key: "Enter",
                    description: "Open or adopt row",
                },
                KeyBinding {
                    key: "Esc",
                    description: "Clear filter / Back",
                },
            ],
        }]
    }
}

impl Screen for FleetBoardScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        let Event::Key(KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            ..
        }) = event
        else {
            return ScreenAction::None;
        };
        self.status = None;

        // Adopt confirm: swallows every key so typing cannot change the list
        // behind it. Only `y`/`Y` adopts.
        if self.confirm_open {
            self.confirm_open = false;
            if confirms_adopt(code, *modifiers) {
                return self.adopt_action();
            }
            return ScreenAction::None;
        }

        match code {
            KeyCode::Esc => {
                if self.filter.is_empty() {
                    ScreenAction::Pop
                } else {
                    self.filter.set_text("");
                    self.reapply();
                    ScreenAction::None
                }
            }
            KeyCode::Up => {
                self.move_up();
                ScreenAction::None
            }
            KeyCode::Down => {
                self.move_down();
                ScreenAction::None
            }
            KeyCode::Tab => {
                self.sort = self.sort.toggled();
                self.reapply();
                ScreenAction::None
            }
            KeyCode::Enter => self.activate(),
            KeyCode::Backspace => self.edit_filter(event),
            KeyCode::Char(_) if is_text_input(*modifiers) => self.edit_filter(event),
            _ => ScreenAction::None,
        }
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_impl(f, area, theme);
    }

    fn footer_hints(&self) -> Vec<(&'static str, &'static str)> {
        // `y` types into the filter in the list view, so it is listed only
        // while the confirm is open.
        if self.confirm_pending() {
            return vec![("y", "Adopt"), ("Esc", "Cancel")];
        }
        vec![
            ("↑/↓", "Navigate"),
            ("Type", "Filter"),
            ("Tab", "Sort"),
            ("Enter", "Open/Adopt"),
            ("Esc", "Back"),
        ]
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Insert)
    }
}

impl FleetBoardScreen {
    /// Feed a key to the filter field and re-filter when its text changed.
    fn edit_filter(&mut self, event: &Event) -> ScreenAction {
        if self.filter.input(event.clone()) {
            self.reapply();
        }
        ScreenAction::None
    }
}

/// Only plain and Shift-modified keys type filter text. Ctrl, Alt and Super
/// chords are commands, so they must not leak into the filter.
fn is_text_input(modifiers: KeyModifiers) -> bool {
    !modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
}

#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod tests;
