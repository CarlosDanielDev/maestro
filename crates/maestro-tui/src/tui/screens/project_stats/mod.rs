mod draw;
mod draw_helpers;
mod risk;
pub mod types;

pub use risk::{MilestoneRisk, risk_of};
pub use types::{
    IssueCounts, LocalStats, MilestoneProgress, RecentActivityRow, Section, SessionMetrics,
};

use crate::provider::types::Milestone;
use crate::session::types::{Session, SessionStatus};

use super::{Screen, ScreenAction};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::theme::Theme;
use chrono::{DateTime, Utc};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{Frame, layout::Rect};

pub struct ProjectStatsScreen {
    pub local: Section<LocalStats>,
    pub milestones: Section<Vec<MilestoneProgress>>,
    pub issues: Section<IssueCounts>,
    pub(super) scroll_offset: usize,
    spinner_tick: usize,
    /// Clock for age labels. Set by the caller before each draw.
    now: DateTime<Utc>,
}

impl ProjectStatsScreen {
    pub fn new() -> Self {
        Self {
            local: Section::Loading,
            milestones: Section::Loading,
            issues: Section::Loading,
            scroll_offset: 0,
            spinner_tick: 0,
            now: Utc::now(),
        }
    }

    pub fn set_spinner_context(&mut self, spinner_tick: usize) {
        self.spinner_tick = spinner_tick;
    }

    pub fn set_now(&mut self, now: DateTime<Utc>) {
        self.now = now;
    }

    pub fn apply_local(&mut self, result: anyhow::Result<LocalStats>) {
        self.local = Section::from_result(result, Utc::now());
    }

    pub fn apply_milestones(&mut self, result: anyhow::Result<Vec<MilestoneProgress>>) {
        self.milestones = Section::from_result(result, Utc::now());
    }

    pub fn apply_issues(&mut self, result: anyhow::Result<IssueCounts>) {
        self.issues = Section::from_result(result, Utc::now());
    }

    /// Called when the tab is opened again. Cached sections keep their data
    /// and age; failed sections go back to `Loading` so they retry. The
    /// returned plan says which GitHub parts must be fetched again.
    pub fn start_refresh(&mut self) -> FetchPlan {
        self.scroll_offset = 0;
        retry_if_failed(&mut self.milestones);
        retry_if_failed(&mut self.issues);
        retry_if_failed(&mut self.local);
        FetchPlan {
            milestones: !is_ready(&self.milestones),
            issues: !is_ready(&self.issues),
        }
    }

    fn max_scroll(&self) -> usize {
        match &self.local {
            Section::Ready { value, .. } => value.recent_activity.len().saturating_sub(1),
            _ => 0,
        }
    }
}

fn retry_if_failed<T>(section: &mut Section<T>) {
    if matches!(section, Section::Failed { .. }) {
        *section = Section::Loading;
    }
}

fn is_ready<T>(section: &Section<T>) -> bool {
    matches!(section, Section::Ready { .. })
}

/// Which GitHub parts a Project Stats fetch must load. Local stats are
/// always rebuilt, since they cost nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchPlan {
    pub milestones: bool,
    pub issues: bool,
}

impl Default for ProjectStatsScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// Sessions and recent runs, built from local state only.
pub fn local_stats(local_sessions: &[Session]) -> LocalStats {
    let mut sessions = SessionMetrics::default();
    for s in local_sessions {
        sessions.total_sessions += 1;
        if matches!(s.status, SessionStatus::Completed) {
            sessions.completed_sessions += 1;
        }
        sessions.total_cost_usd += s.cost_usd;
        sessions.total_input_tokens += s.token_usage.input_tokens;
        sessions.total_output_tokens += s.token_usage.output_tokens;
    }

    let recent_activity = local_sessions
        .iter()
        .rev()
        .take(10)
        .map(|s| RecentActivityRow {
            issue_number: s.issue_number,
            label: s
                .issue_title
                .clone()
                .unwrap_or_else(|| s.last_message.clone()),
            status: s.status.label().to_string(),
            cost_usd: s.cost_usd,
            elapsed: format_elapsed(s),
        })
        .collect();

    LocalStats {
        sessions,
        recent_activity,
    }
}

pub fn milestone_progress(milestones: Vec<Milestone>) -> Vec<MilestoneProgress> {
    milestones
        .into_iter()
        .map(|m| MilestoneProgress {
            title: m.title,
            closed: m.closed_issues,
            total: m.open_issues + m.closed_issues,
            due_on: m.due_on.as_deref().and_then(parse_github_time),
            created_at: m.created_at.as_deref().and_then(parse_github_time),
        })
        .collect()
}

fn parse_github_time(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// How old a cached section is, for its panel title.
pub fn age_label(fetched_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let secs = (now - fetched_at).num_seconds().max(0);
    match secs {
        0..60 => "just now".to_string(),
        60..3600 => format!("{}m ago", secs / 60),
        3600..86400 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86400),
    }
}

fn format_elapsed(s: &Session) -> String {
    let Some(start) = s.started_at else {
        return "—".to_string();
    };
    let end = s.finished_at.unwrap_or_else(chrono::Utc::now);
    let secs = (end - start).num_seconds().max(0);
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h", secs / 3600)
    }
}

impl KeymapProvider for ProjectStatsScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        vec![KeyBindingGroup {
            title: "Project Stats",
            bindings: vec![
                KeyBinding {
                    key: "j/Down",
                    description: "Scroll recent activity down",
                },
                KeyBinding {
                    key: "k/Up",
                    description: "Scroll recent activity up",
                },
                KeyBinding {
                    key: "Esc",
                    description: "Back",
                },
            ],
        }]
    }
}

impl Screen for ProjectStatsScreen {
    fn handle_input(&mut self, event: &Event, mode: InputMode) -> ScreenAction {
        if let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            if mode == InputMode::Insert {
                return ScreenAction::None;
            }
            match code {
                KeyCode::Char('j') | KeyCode::Down if self.scroll_offset < self.max_scroll() => {
                    self.scroll_offset += 1;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.scroll_offset = self.scroll_offset.saturating_sub(1);
                }
                KeyCode::Esc => return ScreenAction::Pop,
                _ => {}
            }
        }
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_impl(f, area, theme);
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests;
