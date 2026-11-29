use super::milestone_plan::{MilestonePlan, plan_milestone};
use super::milestone_rows as rows;
use super::{Screen, ScreenAction, sanitize_for_terminal};
use crate::provider::types::{Issue, Milestone};
use crate::tui::app::TuiMode;
use crate::tui::ds::fit::ellipsize_line;
use crate::tui::ds::md_block::md_block;
use crate::tui::icons::{self, IconId};
use crate::tui::navigation::InputMode;
use crate::tui::navigation::keymap::{KeyBinding, KeyBindingGroup, KeymapProvider};
use crate::tui::theme::Theme;
use crate::tui::widgets::BrailleSpinner;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MilestoneEntry {
    pub number: u64,
    pub title: String,
    pub description: String,
    pub state: String,
    pub open_issues: u32,
    pub closed_issues: u32,
    pub issues: Vec<Issue>,
}

impl From<(Milestone, Vec<Issue>)> for MilestoneEntry {
    fn from((ms, issues): (Milestone, Vec<Issue>)) -> Self {
        Self {
            number: ms.number,
            title: ms.title,
            description: ms.description,
            state: ms.state,
            open_issues: ms.open_issues,
            closed_issues: ms.closed_issues,
            issues,
        }
    }
}

impl MilestoneEntry {
    pub fn progress_ratio(&self) -> f64 {
        let total = self.open_issues as f64 + self.closed_issues as f64;
        if total == 0.0 {
            return 0.0;
        }
        self.closed_issues as f64 / total
    }

    pub fn total_issues(&self) -> u32 {
        self.open_issues + self.closed_issues
    }
}

/// Right-pane tabs in the compact milestone view (#325).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MilestoneTab {
    /// Scrollable list of issues belonging to the selected milestone.
    #[default]
    IssueList,
    /// Markdown preview of the focused issue.
    IssuePreview,
}

impl MilestoneTab {
    pub fn cycle(self) -> Self {
        match self {
            Self::IssueList => Self::IssuePreview,
            Self::IssuePreview => Self::IssueList,
        }
    }
}

pub struct MilestoneScreen {
    pub(crate) milestones: Vec<MilestoneEntry>,
    /// One plan per milestone (#1269). `Err` says why there is none: its
    /// issue fetch failed, or its Blocked By graph has a cycle.
    plans: Vec<Result<MilestonePlan, String>>,
    /// Milestones whose issue fetch failed, with the error.
    failed: HashMap<u64, String>,
    /// Blockers the list did not return, looked up one by one (closed ones,
    /// other milestones). Known to the plans, not listed.
    blockers: Vec<Issue>,
    /// Live sessions' issues; the plans add them to the label claims, the
    /// same set the Run queue uses.
    claimed: HashSet<u64>,
    per_session_cap_usd: f64,
    pub(crate) selected: usize,
    scroll_offset: usize,
    pub(crate) loading: bool,
    /// Last known visible slots from draw, used for scroll sync.
    last_visible_slots: usize,
    /// Active tab in the right pane (#325).
    pub active_tab: MilestoneTab,
    /// Focused issue index within the right-pane Issue List tab (#325).
    pub focused_issue: usize,
    spinner_tick: usize,
    /// Set by `r` (#1265); dispatch takes it and queues `FetchMilestones`.
    reload_requested: bool,
}

impl MilestoneScreen {
    pub fn new(milestones: Vec<MilestoneEntry>) -> Self {
        let mut screen = Self {
            milestones: Vec::new(),
            plans: Vec::new(),
            failed: HashMap::new(),
            blockers: Vec::new(),
            claimed: HashSet::new(),
            per_session_cap_usd: 0.0,
            selected: 0,
            scroll_offset: 0,
            loading: false,
            last_visible_slots: 6,
            active_tab: MilestoneTab::default(),
            focused_issue: 0,
            spinner_tick: 0,
            reload_requested: false,
        };
        screen.set_milestones(milestones, Vec::new(), HashMap::new(), 0.0);
        screen
    }

    /// Replace the milestones and plan each one (#1269). `blockers` are the
    /// looked-up blockers the list did not return; `failed` names the
    /// milestones whose issue fetch failed; `per_session_cap_usd` prices
    /// the worst case.
    pub fn set_milestones(
        &mut self,
        milestones: Vec<MilestoneEntry>,
        blockers: Vec<Issue>,
        failed: HashMap<u64, String>,
        per_session_cap_usd: f64,
    ) {
        self.milestones = milestones;
        self.blockers = blockers;
        self.failed = failed;
        self.per_session_cap_usd = per_session_cap_usd;
        self.selected = self.selected.min(self.milestones.len().saturating_sub(1));
        self.replan();
    }

    /// The live sessions' issues. Plans again only when the set changed.
    pub fn set_claimed(&mut self, claimed: HashSet<u64>) {
        if claimed != self.claimed {
            self.claimed = claimed;
            self.replan();
        }
    }

    fn replan(&mut self) {
        // Fresh lists last: a later entry wins in `plan_milestone`.
        let listed = self.milestones.iter().flat_map(|m| m.issues.iter());
        let known: Vec<&Issue> = self.blockers.iter().chain(listed).collect();
        self.plans = (self.milestones.iter())
            .map(|m| {
                if let Some(e) = self.failed.get(&m.number) {
                    return Err(format!("issues not loaded ({e}); r retries"));
                }
                let cap = self.per_session_cap_usd;
                plan_milestone(&m.issues, known.iter().copied(), &self.claimed, cap)
                    .map_err(|e| format!("not planned: {e}"))
            })
            .collect();
    }

    /// The plan of milestone `number`, or why there is none.
    pub fn plan_for(&self, number: u64) -> Option<&Result<MilestonePlan, String>> {
        let i = self.milestones.iter().position(|m| m.number == number)?;
        self.plans.get(i)
    }

    /// START of milestone `i`: the issues `⏎` in its Run queue launches.
    /// `None` when it has no plan.
    pub fn start_count(&self, i: usize) -> Option<usize> {
        self.plans
            .get(i)?
            .as_ref()
            .ok()
            .map(MilestonePlan::start_count)
    }

    fn selected_number(&self) -> u64 {
        self.milestones.get(self.selected).map_or(0, |m| m.number)
    }

    fn selected_plan(&self) -> Option<&MilestonePlan> {
        self.plans.get(self.selected)?.as_ref().ok()
    }

    /// True once after `r` asked for a reload (#1265).
    pub fn take_reload(&mut self) -> bool {
        std::mem::take(&mut self.reload_requested)
    }

    pub fn set_spinner_context(&mut self, spinner_tick: usize) {
        self.spinner_tick = spinner_tick;
    }

    /// Cycle to the next right-pane tab. Returns the new tab.
    pub fn cycle_tab(&mut self) -> MilestoneTab {
        self.active_tab = self.active_tab.cycle();
        self.active_tab
    }

    pub fn set_tab(&mut self, tab: MilestoneTab) {
        self.active_tab = tab;
    }

    /// Open issues of the selected milestone in plan order (#1269): each
    /// wave of `work::run_plan`, then the held issues. Without a plan, the
    /// open issues by number.
    pub fn sorted_issues(&self) -> Vec<&Issue> {
        let Some(entry) = self.milestones.get(self.selected) else {
            return Vec::new();
        };
        let Some(plan) = self.selected_plan() else {
            let mut open: Vec<&Issue> = (entry.issues.iter())
                .filter(|i| i.state.eq_ignore_ascii_case("open"))
                .collect();
            open.sort_by_key(|i| i.number);
            return open;
        };
        let by_number = |n: &u64| entry.issues.iter().find(|i| i.number == *n);
        let mut out: Vec<&Issue> = plan
            .plan
            .waves
            .iter()
            .flatten()
            .filter_map(by_number)
            .collect();
        out.extend(plan.plan.deferred.iter().filter_map(|(n, _)| by_number(n)));
        out
    }

    /// The plan level of each sorted issue: its wave index, `waves.len()`
    /// for held. Same order as [`Self::sorted_issues`].
    fn sorted_levels(&self) -> Vec<(usize, &Issue)> {
        let waves = self.selected_plan().map_or(&[][..], |p| &p.plan.waves[..]);
        self.sorted_issues()
            .into_iter()
            .map(|i| {
                let level = (waves.iter())
                    .position(|w| w.contains(&i.number))
                    .unwrap_or(waves.len());
                (level, i)
            })
            .collect()
    }

    fn focused_issue_clamped(&self) -> usize {
        let len = self.sorted_issues().len();
        if len == 0 {
            0
        } else {
            self.focused_issue.min(len - 1)
        }
    }

    /// Draw with the icon mode passed in (tests pin it).
    pub(crate) fn draw_impl(&mut self, f: &mut Frame, area: Rect, theme: &Theme, nerd: bool) {
        // #325 compact layout: left = milestone list, right = tabbed
        // (issue list / preview). Key hints live in the footer (#1258).
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
            .split(area);

        self.draw_milestone_list(f, body[0], theme, nerd);
        self.draw_right_pane(f, body[1], theme, nerd);
    }

    fn draw_right_pane(&self, f: &mut Frame, area: Rect, theme: &Theme, nerd: bool) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(2), Constraint::Min(1)])
            .split(area);
        self.draw_tab_bar(f, chunks[0], theme);
        match self.active_tab {
            MilestoneTab::IssueList => self.draw_tab_issue_list(f, chunks[1], theme, nerd),
            MilestoneTab::IssuePreview => self.draw_tab_issue_preview(f, chunks[1], theme, nerd),
        }
    }

    fn draw_tab_bar(&self, f: &mut Frame, area: Rect, theme: &Theme) {
        let mk = |label: &'static str, key: char, tab: MilestoneTab| {
            let active = self.active_tab == tab;
            let style = if active {
                Style::default()
                    .fg(theme.accent_identifier)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
            } else {
                Style::default().fg(theme.text_secondary)
            };
            Span::styled(format!("[{}] {}  ", key, label), style)
        };
        let line = Line::from(vec![
            mk("Issues", '1', MilestoneTab::IssueList),
            mk("Preview", '2', MilestoneTab::IssuePreview),
        ]);
        f.render_widget(Paragraph::new(line), area);
    }

    fn draw_tab_issue_list(&self, f: &mut Frame, area: Rect, theme: &Theme, nerd: bool) {
        let title = self
            .milestones
            .get(self.selected)
            .map_or_else(|| "Issues".to_string(), |e| sanitize_for_terminal(&e.title));
        let block = theme.styled_block(&title, false);
        let inner = block.inner(area);
        f.render_widget(block, area);

        let levels = self.sorted_levels();
        if levels.is_empty() && !self.failed.contains_key(&self.selected_number()) {
            let msg = if let Some(entry) = self.milestones.get(self.selected) {
                format!("  {} — no issues loaded", entry.title)
            } else {
                "  Select a milestone".to_string()
            };
            f.render_widget(
                Paragraph::new(msg).style(Style::default().fg(theme.text_secondary)),
                inner,
            );
            return;
        }
        let plan = match self.plans.get(self.selected) {
            Some(Ok(plan)) => plan,
            Some(Err(why)) => {
                let line = Line::from(Span::styled(
                    format!("  ! {}", sanitize_for_terminal(why)),
                    Style::default().fg(theme.accent_warning),
                ));
                f.render_widget(
                    Paragraph::new(line).wrap(ratatui::widgets::Wrap { trim: false }),
                    inner,
                );
                return;
            }
            None => return,
        };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(2)])
            .split(inner);
        let width = chunks[0].width as usize;
        let issues: Vec<&Issue> = levels.iter().map(|(_, i)| *i).collect();
        let focused = self.focused_issue_clamped();
        let mut lines = vec![rows::summary(plan, &issues, theme, nerd)];
        let mut focused_line = 0;
        let mut level = usize::MAX;
        let waves = plan.plan.waves.len();
        for (i, (l, issue)) in levels.iter().enumerate() {
            if *l != level {
                level = *l;
                let label = if level < waves {
                    format!(" LEVEL {level}")
                } else {
                    " HELD".to_string()
                };
                lines.push(Line::from(Span::styled(
                    label,
                    Style::default()
                        .fg(theme.text_secondary)
                        .add_modifier(Modifier::BOLD),
                )));
            }
            if i == focused {
                focused_line = lines.len();
            }
            let r = plan.readiness(issue.number);
            lines.push(rows::issue_row(issue, r, width, i == focused, theme, nerd));
        }
        let height = chunks[0].height as usize;
        let skip = (focused_line + 1).saturating_sub(height);
        let lines: Vec<Line> = (lines.into_iter().skip(skip).take(height))
            .map(|l| ellipsize_line(l, width))
            .collect();
        f.render_widget(Paragraph::new(lines), chunks[0]);
        let card: Vec<Line> = rows::run_card(plan, theme)
            .into_iter()
            .map(|l| ellipsize_line(l, width))
            .collect();
        f.render_widget(Paragraph::new(card), chunks[1]);
    }

    fn draw_tab_issue_preview(&self, f: &mut Frame, area: Rect, theme: &Theme, nerd: bool) {
        let block = theme.styled_block("Preview", false);
        let inner = block.inner(area);
        f.render_widget(block, area);

        let issues = self.sorted_issues();
        let focused = self.focused_issue_clamped();
        let Some(issue) = issues.get(focused) else {
            f.render_widget(
                Paragraph::new("  No issue to preview")
                    .style(Style::default().fg(theme.text_secondary)),
                inner,
            );
            return;
        };

        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(vec![
            Span::styled(
                format!("#{}  ", issue.number),
                Style::default()
                    .fg(theme.accent_identifier)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                sanitize_for_terminal(&issue.title),
                Style::default().add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(self.facts_line(issue, theme, nerd));
        lines.push(Line::from(""));
        let body = md_block(&sanitize_for_terminal(&issue.body), theme, inner.width);
        lines.extend(body.lines);
        f.render_widget(
            Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
            inner,
        );
    }

    /// `○ ready · level 0 · blocked by #10, #11 · 3 files`.
    fn facts_line(&self, issue: &Issue, theme: &Theme, nerd: bool) -> Line<'static> {
        let mut facts = Vec::new();
        if let Some(plan) = self.selected_plan() {
            facts.push(rows::readiness_chip(plan.readiness(issue.number), nerd));
            if let Some(l) = plan
                .plan
                .waves
                .iter()
                .position(|w| w.contains(&issue.number))
            {
                facts.push(format!("level {l}"));
            }
        }
        // Another repository's ref is shown as written (`acme/sdk#5`).
        let (local, other) = super::milestone_plan::blocked_by_refs(&issue.body);
        let refs: Vec<String> = (local.iter().map(|n| format!("#{n}")))
            .chain(other.into_iter().map(|r| format!("{r} (other repo)")))
            .map(|r| sanitize_for_terminal(&r))
            .collect();
        if !refs.is_empty() {
            facts.push(format!("blocked by {}", refs.join(", ")));
        }
        facts.push(
            match crate::work::conflicts::files_to_modify_from_body(&issue.body) {
                Some(files) => format!("{} files", files.len()),
                None => "! no files listed".to_string(),
            },
        );
        Line::from(Span::styled(
            facts.join(" · "),
            Style::default().fg(theme.text_secondary),
        ))
    }

    #[allow(dead_code)]
    #[allow(clippy::needless_pass_by_ref_mut)] // Reason: &mut reserved for future tick-driven state mutations
    pub fn tick(&mut self) {
        self.spinner_tick = self.spinner_tick.wrapping_add(1);
    }

    pub fn selected_milestone(&self) -> Option<&MilestoneEntry> {
        self.milestones.get(self.selected)
    }

    fn sync_scroll(&mut self) {
        if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + self.last_visible_slots {
            self.scroll_offset = self.selected - self.last_visible_slots + 1;
        }
    }

    /// #326: open the Issue Wizard pre-filled with the selected milestone
    /// and a suggested Blocked By list derived from the milestone's open
    /// issues.
    fn handle_create_issue(&self) -> ScreenAction {
        let Some(entry) = self.milestones.get(self.selected) else {
            return ScreenAction::None;
        };
        let suggested = suggest_blocked_by_for_new_issue(&entry.issues);
        ScreenAction::OpenIssueWizardForMilestone {
            milestone: entry.number,
            suggested_blocked_by: suggested,
        }
    }

    /// `R` (#1269): open the Run queue for the selected milestone. It never
    /// spawns; the Run queue's launch dialog is the only spend step.
    fn handle_plan_run(&self) -> ScreenAction {
        match self.milestones.get(self.selected) {
            // No plan (fetch failed, cycle): the Run queue path toasts why.
            Some(entry)
                if entry.issues.iter().any(|i| i.state == "open")
                    || self.failed.contains_key(&entry.number) =>
            {
                ScreenAction::PlanRun {
                    milestone: entry.number,
                }
            }
            _ => ScreenAction::None,
        }
    }

    fn draw_milestone_list(&mut self, f: &mut Frame, area: Rect, theme: &Theme, nerd: bool) {
        let title = format!(
            "{} Milestones",
            icons::get_for_mode(IconId::Milestone, nerd)
        );
        let block = theme
            .styled_block(&title, false)
            .border_style(Style::default().fg(theme.border_active));

        if self.loading {
            let para = Paragraph::new(BrailleSpinner::render(
                self.spinner_tick,
                "Loading milestones...",
                true,
                theme,
            ))
            .style(Style::default().fg(theme.accent_warning))
            .block(block);
            f.render_widget(para, area);
            return;
        }

        if self.milestones.is_empty() {
            let para = Paragraph::new("  No milestones found")
                .style(Style::default().fg(theme.text_secondary))
                .block(block);
            f.render_widget(para, area);
            return;
        }

        let inner = block.inner(area);
        f.render_widget(block, area);

        // One row per milestone (#1269); the last row is the legend.
        let visible_slots = (inner.height as usize).saturating_sub(1);
        self.last_visible_slots = visible_slots.max(1);
        let width = inner.width as usize;
        let mut lines: Vec<Line> = (self.milestones.iter().enumerate())
            .skip(self.scroll_offset)
            .take(visible_slots)
            .map(|(idx, entry)| {
                let ready = self.start_count(idx);
                rows::milestone_row(entry, ready, width, idx == self.selected, theme, nerd)
            })
            .collect();
        lines.resize(visible_slots, Line::from(""));
        lines.push(rows::legend(theme, width));
        f.render_widget(Paragraph::new(lines), inner);
    }
}

/// #326: suggest a `Blocked By` list for a new issue inserted into a
/// milestone. Picks the open issues at the deepest existing dependency
/// level — typically a leaf of the current chain — so a new "next step"
/// issue is wired up correctly without manual graph editing.
pub fn suggest_blocked_by_for_new_issue(issues: &[Issue]) -> Vec<u64> {
    let open: Vec<&Issue> = issues.iter().filter(|i| i.state == "open").collect();
    if open.is_empty() {
        return Vec::new();
    }
    let max_level = open
        .iter()
        .map(|i| count_blocked_by(&i.body))
        .max()
        .unwrap_or(0);
    let mut leaves: Vec<u64> = open
        .into_iter()
        .filter(|i| count_blocked_by(&i.body) == max_level)
        .map(|i| i.number)
        .collect();
    leaves.sort();
    leaves
}

/// #326: insert a new issue into the milestone's `## Dependency Graph`
/// section. Adds a new "Level N" if `blocked_by` is non-empty and the
/// referenced issues live in the previous level; otherwise appends to
/// Level 0.
///
/// Currently only exercised by tests — the milestone-description PATCH
/// after a wizard-driven create lands in a follow-up issue.
#[allow(dead_code)]
pub fn update_milestone_dependency_graph(
    description: &str,
    new_issue_number: u64,
    new_issue_title: &str,
    blocked_by: &[u64],
) -> String {
    let bullet = format!("• #{} {}", new_issue_number, new_issue_title);

    // Locate the dep-graph section. If absent, append a fresh one.
    let Some(start) = find_section_start(description, "## Dependency Graph") else {
        let mut out = description.to_string();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("\n## Dependency Graph (Implementation Order)\n\n");
        out.push_str(if blocked_by.is_empty() {
            "Level 0 — no dependencies:\n"
        } else {
            "Level 1 — depends on prior issues:\n"
        });
        out.push_str(&bullet);
        out.push('\n');
        return out;
    };

    // Find the section's body and split off the trailing content.
    let after = &description[start..];
    let (section_body, rest) = match after.find("\n## ") {
        Some(idx) => (&after[..idx], &after[idx..]),
        None => (after, ""),
    };

    let updated = if blocked_by.is_empty() {
        insert_into_level_zero(section_body, &bullet)
    } else {
        append_new_level(section_body, &bullet, blocked_by)
    };

    let mut out = String::with_capacity(description.len() + bullet.len() + 64);
    out.push_str(&description[..start]);
    out.push_str(&updated);
    out.push_str(rest);
    out
}

#[allow(dead_code)]
fn find_section_start(description: &str, header: &str) -> Option<usize> {
    description
        .lines()
        .scan(0usize, |pos, line| {
            let p = *pos;
            *pos += line.len() + 1;
            Some((p, line))
        })
        .find(|(_, line)| line.trim_start().starts_with(header))
        .map(|(p, _)| p)
}

#[allow(dead_code)]
fn insert_into_level_zero(section: &str, bullet: &str) -> String {
    let mut out = String::with_capacity(section.len() + bullet.len() + 1);
    let mut found = false;
    for (i, line) in section.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
        if !found && line.trim_start().starts_with("Level 0") {
            out.push('\n');
            out.push_str(bullet);
            found = true;
        }
    }
    if !found {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("\nLevel 0 — no dependencies:\n");
        out.push_str(bullet);
    }
    if !section.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[allow(dead_code)]
fn append_new_level(section: &str, bullet: &str, blocked_by: &[u64]) -> String {
    // Find the highest existing level number.
    let max_level = section
        .lines()
        .filter_map(|l| {
            let trimmed = l.trim_start();
            trimmed.strip_prefix("Level ").and_then(|rest| {
                rest.split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<u32>().ok())
            })
        })
        .max()
        .unwrap_or(0);
    let new_level = max_level + 1;
    let dep_list = blocked_by
        .iter()
        .map(|n| format!("#{}", n))
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = section.trim_end().to_string();
    out.push('\n');
    out.push_str(&format!(
        "\nLevel {} — depends on {}:\n{}\n",
        new_level, dep_list, bullet
    ));
    out
}

/// Counts `#NNN` references inside the `## Blocked By` section of an issue
/// body. Used by `MilestoneScreen::sorted_issues` to approximate the
/// dependency level — Level 0 = no dependencies, Level N = depends on N
/// other issues. Section bounds come from the shared dag reader, so split
/// or tabbed headers are found and a bare `##` heading line ends the
/// section. Returns 0 if the section is missing or contains "None".
pub(crate) fn count_blocked_by(body: &str) -> usize {
    let Some(section) = crate::orchestration::dag::blocked_by_section(body) else {
        return 0;
    };
    let mut count = 0usize;
    for line in section.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // A line like "- #123 title" or "* #45 ..." or "- None"
        let after_bullet = trimmed.trim_start_matches(['-', '*', ' ']);
        if let Some(after_hash) = after_bullet.strip_prefix('#')
            && after_hash
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
        {
            count += 1;
        }
    }
    count
}

impl KeymapProvider for MilestoneScreen {
    fn keybindings(&self) -> Vec<KeyBindingGroup> {
        vec![KeyBindingGroup {
            title: "Milestones",
            bindings: vec![
                KeyBinding {
                    key: "j/Down",
                    description: "Move down",
                },
                KeyBinding {
                    key: "k/Up",
                    description: "Move up",
                },
                KeyBinding {
                    key: "Enter",
                    description: "View issues",
                },
                KeyBinding {
                    key: "Esc",
                    description: "Back",
                },
            ],
        }]
    }
}

impl Screen for MilestoneScreen {
    fn handle_input(&mut self, event: &Event, _mode: InputMode) -> ScreenAction {
        if let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            ..
        }) = event
        {
            match code {
                KeyCode::Esc => return ScreenAction::Pop,
                KeyCode::Tab => {
                    self.cycle_tab();
                }
                KeyCode::Char('1') => {
                    self.set_tab(MilestoneTab::IssueList);
                }
                KeyCode::Char('2') => {
                    self.set_tab(MilestoneTab::IssuePreview);
                }
                KeyCode::Char('J') => {
                    let len = self.sorted_issues().len();
                    if len > 0 && self.focused_issue + 1 < len {
                        self.focused_issue += 1;
                    }
                }
                KeyCode::Char('K') => {
                    self.focused_issue = self.focused_issue.saturating_sub(1);
                }
                KeyCode::Char('j') | KeyCode::Down
                    if !self.milestones.is_empty() && self.selected < self.milestones.len() - 1 =>
                {
                    self.selected += 1;
                    self.focused_issue = 0;
                    self.sync_scroll();
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    let prev = self.selected;
                    self.selected = self.selected.saturating_sub(1);
                    if self.selected != prev {
                        self.focused_issue = 0;
                    }
                    self.sync_scroll();
                }
                KeyCode::Enter => {
                    if self.milestones.is_empty() {
                        return ScreenAction::None;
                    }
                    return ScreenAction::Push(TuiMode::IssueBrowser);
                }
                // #1265: `r` reloads, as on every other screen; run-all
                // moved to `R` (its queue review asks before 2+ spawns).
                KeyCode::Char('r') => {
                    self.loading = true;
                    self.reload_requested = true;
                }
                KeyCode::Char('R') => {
                    return self.handle_plan_run();
                }
                KeyCode::Char('c') => {
                    return self.handle_create_issue();
                }
                KeyCode::Char('t') => {
                    if let Some(entry) = self.selected_milestone() {
                        let seed: Vec<u64> = entry
                            .issues
                            .iter()
                            .filter(|i| i.state == "open")
                            .map(|i| i.number)
                            .collect();
                        return ScreenAction::PushTeamWizard {
                            mode: crate::tui::screens::team_wizard::TeamWizardMode::Launch,
                            preselect: Some(
                                crate::tui::screens::team_wizard::TeamLaunchInput::Milestone {
                                    number: entry.number,
                                    title: entry.title.clone(),
                                    seed_issues: seed,
                                },
                            ),
                        };
                    }
                }
                _ => {}
            }
        }
        ScreenAction::None
    }

    fn draw(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        self.draw_impl(f, area, theme, icons::use_nerd_font());
    }

    fn footer_hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("Enter", "View Issues"),
            ("Tab", "Switch Tab"),
            ("r", "Reload"),
            ("R", "Plan run"),
            ("Esc", "Back"),
        ]
    }

    fn desired_input_mode(&self) -> Option<InputMode> {
        Some(InputMode::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::screens::test_helpers::key_event;
    use crossterm::event::KeyCode;

    fn make_issue(number: u64) -> Issue {
        Issue {
            number,
            title: format!("Issue #{}", number),
            body: String::new(),
            labels: vec![],
            state: "open".to_string(),
            html_url: format!("https://github.com/owner/repo/issues/{}", number),
            milestone: None,
            assignees: vec![],
        }
    }

    fn make_entry(number: u64, open: u32, closed: u32) -> MilestoneEntry {
        MilestoneEntry {
            number,
            title: format!("Milestone v{}", number),
            description: String::new(),
            state: "open".to_string(),
            open_issues: open,
            closed_issues: closed,
            issues: vec![],
        }
    }

    fn make_entry_with_issues(number: u64, issues: Vec<Issue>) -> MilestoneEntry {
        let open = issues.len() as u32;
        MilestoneEntry {
            number,
            title: format!("Milestone v{}", number),
            description: String::new(),
            state: "open".to_string(),
            open_issues: open,
            closed_issues: 0,
            issues,
        }
    }

    // ---- #325 compact view: tab switching and dependency sorting ----

    fn make_issue_with_body(number: u64, body: &str) -> Issue {
        let mut i = make_issue(number);
        i.body = body.to_string();
        i
    }

    #[test]
    fn new_screen_starts_on_issue_list_tab() {
        let s = MilestoneScreen::new(vec![]);
        assert_eq!(s.active_tab, MilestoneTab::IssueList);
    }

    #[test]
    fn tab_key_cycles_to_preview() {
        let mut s = MilestoneScreen::new(vec![make_entry(1, 0, 0)]);
        s.handle_input(&key_event(KeyCode::Tab), InputMode::Normal);
        assert_eq!(s.active_tab, MilestoneTab::IssuePreview);
    }

    #[test]
    fn tab_key_cycles_back_to_list() {
        let mut s = MilestoneScreen::new(vec![make_entry(1, 0, 0)]);
        s.handle_input(&key_event(KeyCode::Tab), InputMode::Normal);
        s.handle_input(&key_event(KeyCode::Tab), InputMode::Normal);
        assert_eq!(s.active_tab, MilestoneTab::IssueList);
    }

    #[test]
    fn key_2_jumps_to_preview() {
        let mut s = MilestoneScreen::new(vec![make_entry(1, 0, 0)]);
        s.handle_input(&key_event(KeyCode::Char('2')), InputMode::Normal);
        assert_eq!(s.active_tab, MilestoneTab::IssuePreview);
    }

    #[test]
    fn key_1_jumps_to_list() {
        let mut s = MilestoneScreen::new(vec![make_entry(1, 0, 0)]);
        s.set_tab(MilestoneTab::IssuePreview);
        s.handle_input(&key_event(KeyCode::Char('1')), InputMode::Normal);
        assert_eq!(s.active_tab, MilestoneTab::IssueList);
    }

    #[test]
    fn count_blocked_by_returns_zero_for_empty_body() {
        assert_eq!(count_blocked_by(""), 0);
    }

    #[test]
    fn count_blocked_by_returns_zero_for_none() {
        let body = "## Blocked By\n\n- None\n";
        assert_eq!(count_blocked_by(body), 0);
    }

    #[test]
    fn count_blocked_by_counts_issue_references() {
        let body = "## Overview\nx\n\n## Blocked By\n\n- #100 first\n- #101 second\n";
        assert_eq!(count_blocked_by(body), 2);
    }

    /// The screen reads the section through the shared dag reader: split or
    /// tabbed `Blocked By` headers are found, and a bare `##` heading line
    /// ends the section (#1575).
    #[test]
    fn milestone_count_blocked_by_reads_split_header_and_stops_at_bare_heading() {
        for header in ["##  Blocked  By", "##\tBlocked\tBy", "## Blocked\nBy"] {
            let body = format!("{header}\n\n- #10 a\n- #11 b\n");
            assert_eq!(count_blocked_by(&body), 2, "{header:?}");
        }
        let bare = "## Blocked By\n\n- #10 a\n\n##\n- #99\n";
        assert_eq!(count_blocked_by(bare), 1);
    }

    /// Normal shapes keep their pre-#1575 results: bullets count; `None`,
    /// prose refs and cross-repo refs do not; refs after the next `## `
    /// heading are excluded.
    #[test]
    fn count_blocked_by_normal_shapes_match_prior_behavior() {
        let cases: &[(&str, usize)] = &[
            ("", 0),
            ("## Blocked By\n\n- None\n", 0),
            ("## Blocked By\n\n- #42\n", 1),
            (
                "## Overview\nx\n\n## Blocked By\n\n- #100 first\n- #101 second\n",
                2,
            ),
            ("## Blocked By\n\n- #10 a\n- #20 b\n\n## Next\n- #99\n", 2),
            ("## Blocked By\n\n- owner/r.s#5\n", 0),
            ("## Blocked By\n\ndepends on #7\n", 0),
        ];
        for (body, expected) in cases {
            assert_eq!(count_blocked_by(body), *expected, "{body:?}");
        }
    }

    #[test]
    fn sorted_issues_orders_level_zero_before_dependent() {
        let issues = vec![
            make_issue_with_body(20, "## Blocked By\n\n- #10 dep\n"),
            make_issue_with_body(10, "## Blocked By\n\n- None\n"),
        ];
        let entry = make_entry_with_issues(1, issues);
        let s = MilestoneScreen::new(vec![entry]);
        let sorted = s.sorted_issues();
        assert_eq!(sorted[0].number, 10);
        assert_eq!(sorted[1].number, 20);
    }

    #[test]
    fn navigating_milestone_resets_focused_issue() {
        let issues = vec![make_issue(10), make_issue(11), make_issue(12)];
        let mut s =
            MilestoneScreen::new(vec![make_entry_with_issues(1, issues), make_entry(2, 0, 0)]);
        s.focused_issue = 2;
        s.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        assert_eq!(s.focused_issue, 0);
    }

    #[test]
    fn shift_j_advances_focused_issue() {
        let issues = vec![make_issue(10), make_issue(11), make_issue(12)];
        let mut s = MilestoneScreen::new(vec![make_entry_with_issues(1, issues)]);
        s.handle_input(&key_event(KeyCode::Char('J')), InputMode::Normal);
        assert_eq!(s.focused_issue, 1);
    }

    #[test]
    fn shift_k_does_not_underflow_focused_issue() {
        let issues = vec![make_issue(10)];
        let mut s = MilestoneScreen::new(vec![make_entry_with_issues(1, issues)]);
        s.handle_input(&key_event(KeyCode::Char('K')), InputMode::Normal);
        assert_eq!(s.focused_issue, 0);
    }

    // ---- #326 create-from-milestone ----

    #[test]
    fn key_c_opens_issue_wizard_for_milestone() {
        let mut s = MilestoneScreen::new(vec![make_entry(7, 0, 0)]);
        let action = s.handle_input(&key_event(KeyCode::Char('c')), InputMode::Normal);
        match action {
            ScreenAction::OpenIssueWizardForMilestone { milestone, .. } => {
                assert_eq!(milestone, 7);
            }
            other => panic!("expected OpenIssueWizardForMilestone, got {:?}", other),
        }
    }

    #[test]
    fn suggest_blocked_by_returns_empty_when_no_open_issues() {
        assert!(suggest_blocked_by_for_new_issue(&[]).is_empty());
    }

    #[test]
    fn suggest_blocked_by_returns_deepest_level_leaves() {
        let issues = vec![
            make_issue_with_body(10, "## Blocked By\n\n- None\n"),
            make_issue_with_body(11, "## Blocked By\n\n- #10\n"),
            make_issue_with_body(12, "## Blocked By\n\n- #10\n- #11\n"),
            make_issue_with_body(13, "## Blocked By\n\n- #10\n- #11\n"),
        ];
        let suggested = suggest_blocked_by_for_new_issue(&issues);
        assert_eq!(suggested, vec![12, 13]);
    }

    #[test]
    fn suggest_blocked_by_skips_closed_issues() {
        let mut closed = make_issue_with_body(10, "## Blocked By\n\n- None\n");
        closed.state = "closed".into();
        let issues = vec![
            closed,
            make_issue_with_body(11, "## Blocked By\n\n- None\n"),
        ];
        let suggested = suggest_blocked_by_for_new_issue(&issues);
        assert_eq!(suggested, vec![11]);
    }

    #[test]
    fn update_dep_graph_appends_new_level_when_blocked_by_present() {
        let desc = "intro\n\n## Dependency Graph (Implementation Order)\n\nLevel 0 — no dependencies:\n• #10 first\n";
        let updated = update_milestone_dependency_graph(desc, 11, "second", &[10]);
        assert!(updated.contains("Level 1 — depends on #10"));
        assert!(updated.contains("• #11 second"));
        // Must preserve the existing Level 0 entries.
        assert!(updated.contains("• #10 first"));
    }

    #[test]
    fn update_dep_graph_inserts_into_level_zero_when_no_blockers() {
        let desc = "## Dependency Graph (Implementation Order)\n\nLevel 0 — no dependencies:\n• #10 first\n";
        let updated = update_milestone_dependency_graph(desc, 11, "second", &[]);
        assert!(updated.contains("• #10 first"));
        assert!(updated.contains("• #11 second"));
        // No new level header was added.
        assert!(!updated.contains("Level 1"));
    }

    #[test]
    fn update_dep_graph_creates_section_when_missing() {
        let desc = "no graph here";
        let updated = update_milestone_dependency_graph(desc, 11, "first", &[]);
        assert!(updated.contains("## Dependency Graph (Implementation Order)"));
        assert!(updated.contains("• #11 first"));
    }

    // ---- initial state ----

    #[test]
    fn milestone_screen_initial_selected_is_zero() {
        let screen = MilestoneScreen::new(vec![make_entry(1, 3, 7), make_entry(2, 1, 2)]);
        assert_eq!(screen.selected, 0);
    }

    #[test]
    fn milestone_screen_loading_flag_initially_false() {
        let screen = MilestoneScreen::new(vec![make_entry(1, 0, 5)]);
        assert!(!screen.loading);
    }

    // ---- navigation ----

    #[test]
    fn milestone_screen_key_j_advances_cursor() {
        let mut screen = MilestoneScreen::new(vec![
            make_entry(1, 0, 0),
            make_entry(2, 0, 0),
            make_entry(3, 0, 0),
        ]);
        screen.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        assert_eq!(screen.selected, 1);
    }

    #[test]
    fn milestone_screen_key_down_advances_cursor() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 0, 0), make_entry(2, 0, 0)]);
        screen.handle_input(&key_event(KeyCode::Down), InputMode::Normal);
        assert_eq!(screen.selected, 1);
    }

    #[test]
    fn milestone_screen_key_k_moves_cursor_up() {
        let mut screen = MilestoneScreen::new(vec![
            make_entry(1, 0, 0),
            make_entry(2, 0, 0),
            make_entry(3, 0, 0),
        ]);
        screen.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        screen.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        screen.handle_input(&key_event(KeyCode::Char('k')), InputMode::Normal);
        assert_eq!(screen.selected, 1);
    }

    #[test]
    fn milestone_screen_key_up_moves_cursor_up() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 0, 0), make_entry(2, 0, 0)]);
        screen.handle_input(&key_event(KeyCode::Down), InputMode::Normal);
        screen.handle_input(&key_event(KeyCode::Up), InputMode::Normal);
        assert_eq!(screen.selected, 0);
    }

    #[test]
    fn milestone_screen_cursor_does_not_underflow() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 0, 0), make_entry(2, 0, 0)]);
        screen.handle_input(&key_event(KeyCode::Char('k')), InputMode::Normal);
        assert_eq!(screen.selected, 0);
    }

    #[test]
    fn milestone_screen_cursor_does_not_overflow() {
        let mut screen = MilestoneScreen::new(vec![
            make_entry(1, 0, 0),
            make_entry(2, 0, 0),
            make_entry(3, 0, 0),
        ]);
        for _ in 0..10 {
            screen.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        }
        assert_eq!(screen.selected, 2);
    }

    // ---- screen actions ----

    #[test]
    fn milestone_screen_esc_returns_pop() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 0, 0)]);
        let action = screen.handle_input(&key_event(KeyCode::Esc), InputMode::Normal);
        assert_eq!(action, ScreenAction::Pop);
    }

    #[test]
    fn milestone_screen_enter_returns_push_issue_browser_with_milestone_number() {
        let mut screen = MilestoneScreen::new(vec![make_entry(7, 3, 0), make_entry(12, 1, 5)]);
        screen.handle_input(&key_event(KeyCode::Char('j')), InputMode::Normal);
        let action = screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
        match action {
            ScreenAction::Push(TuiMode::IssueBrowser) => {}
            other => panic!("Expected Push(IssueBrowser), got {:?}", other),
        }
    }

    #[test]
    fn milestone_screen_empty_list_enter_returns_none() {
        let mut screen = MilestoneScreen::new(vec![]);
        let action = screen.handle_input(&key_event(KeyCode::Enter), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
    }

    #[test]
    fn milestone_screen_key_shift_r_on_milestone_plans_the_run() {
        // #1269: `R` plans the run (Run queue); it never spawns directly.
        let issues = vec![make_issue(10), make_issue(11)];
        let mut screen = MilestoneScreen::new(vec![make_entry_with_issues(1, issues)]);
        let action = screen.handle_input(&key_event(KeyCode::Char('R')), InputMode::Normal);
        assert_eq!(action, ScreenAction::PlanRun { milestone: 1 });
    }

    #[test]
    fn milestone_screen_key_shift_r_on_empty_milestone_returns_none() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 0, 5)]);
        let action = screen.handle_input(&key_event(KeyCode::Char('R')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None);
    }

    #[test]
    fn milestone_screen_key_r_requests_reload_once() {
        let issues = vec![make_issue(10), make_issue(11)];
        let mut screen = MilestoneScreen::new(vec![make_entry_with_issues(1, issues)]);
        let action = screen.handle_input(&key_event(KeyCode::Char('r')), InputMode::Normal);
        assert_eq!(action, ScreenAction::None, "r never launches");
        assert!(screen.loading);
        assert!(screen.take_reload());
        assert!(!screen.take_reload(), "taken once");
    }

    // ---- MilestoneEntry::progress_ratio ----

    #[test]
    fn milestone_entry_progress_ratio_computed_correctly() {
        let entry = make_entry(1, 3, 7);
        let ratio = entry.progress_ratio();
        assert!((ratio - 0.7_f64).abs() < f64::EPSILON * 10.0);
    }

    #[test]
    fn milestone_entry_progress_ratio_zero_when_all_open() {
        let entry = make_entry(1, 5, 0);
        assert_eq!(entry.progress_ratio(), 0.0);
    }

    #[test]
    fn milestone_entry_progress_ratio_one_when_all_closed() {
        let entry = make_entry(1, 0, 5);
        assert_eq!(entry.progress_ratio(), 1.0);
    }

    #[test]
    fn milestone_entry_progress_ratio_zero_when_no_issues() {
        let entry = make_entry(1, 0, 0);
        assert_eq!(entry.progress_ratio(), 0.0);
    }

    // ---- tick ----

    #[test]
    fn milestone_screen_tick_does_not_panic() {
        let mut screen = MilestoneScreen::new(vec![make_entry(1, 2, 3)]);
        screen.tick();
        screen.tick();
        screen.tick();
    }
}
