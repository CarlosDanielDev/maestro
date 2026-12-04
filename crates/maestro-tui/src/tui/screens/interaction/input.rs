//! Input pane, keybind footer, and overlays for the Interaction screen.
//!
//! Renders the multi-line composer — the canonical `Input` since #970,
//! editable while a turn streams with one queued message (#1293) — a
//! one-line keybind footer with the `Ctrl+P` chord greyed when `produce_pr`
//! was unchecked, the End chat dialog rows, and the terminated banner. The
//! `Input` owns the text and cursor.

use super::view_state::CloseReason;
use crate::tui::ds::confirm::TypedConfirm;
use crate::tui::theme::Theme;
use crate::tui::widgets::input::{self, Input, InputConfig, highlight::HighlightSet};
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

/// A fresh composer: multi-line, clipboard on (`⌃V`, palette copy), refs,
/// mentions and markdown highlighted (#970).
pub(super) fn new_editor() -> Input {
    Input::multi_line(
        InputConfig::new()
            .placeholder("Type a prompt to begin…")
            .clipboard(true)
            .highlight(HighlightSet::ALL),
    )
}

/// Render the header naming the agent/CLI, model, and issue the chat is bound
/// to, so the user always knows who they are talking to (#738 QA). The text
/// rides the top border of a square box (#987 QA) so the header reads as one
/// framed unit, distinct from the rounded transcript cards below it. Needs a
/// 2-row `area` (top border + bottom border).
pub(super) fn draw_header(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    agent_label: &str,
    model: &str,
    issue_number: u64,
    issue_title: &str,
) {
    let agent = if agent_label.is_empty() {
        "agent"
    } else {
        agent_label
    };
    let model = if model.is_empty() { "default" } else { model };
    let mut spans = vec![
        Span::styled("─ agent ", Style::default().fg(theme.border_inactive)),
        Span::styled(agent.to_string(), Style::default().fg(theme.accent_info)),
        Span::styled("  ·  model ", Style::default().fg(theme.text_secondary)),
        Span::styled(model.to_string(), Style::default().fg(theme.accent_info)),
        Span::styled(
            format!("  ·  #{issue_number} "),
            Style::default().fg(theme.text_secondary),
        ),
    ];
    if !issue_title.is_empty() {
        spans.push(Span::styled(
            issue_title.to_string(),
            Style::default().fg(theme.text_primary),
        ));
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.border_inactive))
        .title(Line::from(spans))
        .title_alignment(Alignment::Left);
    f.render_widget(block, area);
}

/// Render the composer into `area`. It stays editable while a turn streams
/// (#1293): the title says so and that `⏎` queues. A queued message shows
/// as a `QUEUED` row above the draft until it is sent.
pub(super) fn draw_input(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    editor: &Input,
    (streaming, run_live): (bool, bool),
    queued: Option<&str>,
    (spinner, wave): (char, &str),
) {
    let title = if streaming {
        format!("Message ({spinner} agent responding — ⏎ queues for after this turn)")
    } else if run_live {
        format!("Message ({spinner} agent process still running — ⏎ queues)")
    } else {
        "Message".to_string()
    };
    let block = theme.styled_block(&title, true);
    let mut inner = block.inner(area);
    f.render_widget(block, area);

    if let Some(text) = queued
        && inner.height > 1
    {
        let first = text.lines().next().unwrap_or_default();
        let when = if streaming {
            "sends when this turn ends"
        } else if run_live {
            "waiting for the agent process to exit"
        } else {
            "not sent (turn failed) · ⏎ sends it"
        };
        let warn = Style::default().fg(theme.accent_warning);
        let row = Line::from(vec![
            Span::styled(format!("{wave} QUEUED "), warn),
            Span::styled(
                crate::tui::screens::sanitize_for_terminal(first),
                Style::default().fg(theme.text_primary),
            ),
            Span::styled(
                format!("  · {when}"),
                Style::default().fg(theme.text_secondary),
            ),
        ]);
        f.render_widget(Paragraph::new(row), Rect { height: 1, ..inner });
        inner.y += 1;
        inner.height -= 1;
    }
    // `Input` draws the placeholder, wrap, highlight and the caret (#970).
    input::render(editor, f, inner, theme, true);
}

/// One-line keybind footer rendered as a titled border line (#987 QA): the
/// chords ride a `─` rule like the header box, instead of floating on a blank
/// row. The `Ctrl+P` chord is greyed when the pushup action is unavailable
/// (launched without Produce PR or mid-stream).
pub(super) fn draw_keybar(f: &mut Frame, area: Rect, theme: &Theme, pushup_enabled: bool) {
    let active = Style::default().fg(theme.accent_success);
    let muted = Style::default().fg(theme.text_secondary);
    let border = Style::default().fg(theme.border_inactive);
    let pushup_style = if pushup_enabled { active } else { muted };

    // Lead the chords with a short rule so they sit on a border line.
    let mut spans = vec![
        Span::styled("─ ", border),
        Span::styled("[Enter]", active),
        Span::raw(" Send  "),
        Span::styled("[Shift+Enter]", active),
        Span::raw(" Newline  "),
        Span::styled("[Ctrl+P]", pushup_style),
    ];
    if pushup_enabled {
        spans.push(Span::raw(" /pushup  "));
    } else {
        spans.push(Span::styled(" /pushup (off)  ", muted));
    }
    spans.extend([
        Span::styled("[Ctrl+G]", active),
        Span::raw(" Clear input  "),
        Span::styled("[Ctrl+W]", active),
        Span::raw(" End chat  "),
        Span::styled("[Esc]", active),
        Span::raw(" Back  "),
        Span::styled("[Up/Dn/PgUp/PgDn]", active),
        Span::raw(" Scroll  "),
        Span::styled("[End]", active),
        Span::raw(" Latest "),
    ]);

    // Fill the rest of the row with the rule so the chords read as a border.
    let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    let fill = (area.width as usize).saturating_sub(used);
    if fill > 0 {
        spans.push(Span::styled("─".repeat(fill), border));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

impl super::InteractionScreen {
    /// The `Ctrl+W` End chat dialog (#1293): the shared `TypedConfirm` with
    /// the issue number as the token (the per-session rule of #1261). The
    /// rows key off the same predicate `begin_quit_teardown` uses (a
    /// non-empty trusted `worktree_root`), so they name the wipe exactly
    /// when confirming runs it.
    pub(super) fn end_chat_confirm(&self) -> TypedConfirm {
        let mut rows: Vec<(String, String)> = Vec::new();
        if self.worktree_root.as_os_str().is_empty() {
            rows.push((
                String::new(),
                "No isolated worktree, so nothing is deleted.".into(),
            ));
        } else {
            // The path gets a row of its own (no label), so most real
            // paths fit whole; a longer one keeps its `…/issue-N` end.
            let path = self.worktree_path.display().to_string();
            // Labels fit the dialog's 6-column label slot ("deleted" does not).
            rows.push(("lost".into(), "worktree".into()));
            rows.push((String::new(), fit_tail(&path, ROW_TEXT_COLS)));
            if !self.branch.is_empty() {
                rows.push(("lost".into(), format!("local branch {}", self.branch)));
            }
            rows.push(("lost".into(), "unpushed commits, uncommitted files".into()));
        }
        if self.view.queued.is_some() {
            rows.push(("lost".into(), "the queued message (not sent)".into()));
        }
        rows.push(match self.view.pr_linked {
            Some(pr) => ("kept".into(), format!("PR #{pr} and its remote branch")),
            None => (
                "kept".into(),
                "the remote branch, if pushed (no PR was created)".into(),
            ),
        });
        TypedConfirm::new("End chat?", self.issue_number.to_string(), "end chat", rows)
    }
}

/// Columns an unlabelled `TypedConfirm` row has: the 64-wide dialog minus
/// borders and padding.
const ROW_TEXT_COLS: usize = 64 - 4;

/// `text` cut from the left to `max` columns, so a long worktree path keeps
/// its `…/issue-N` end on one dialog row.
fn fit_tail(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let tail: String = chars[chars.len() - (max - 1)..].iter().collect();
    format!("…{tail}")
}

/// Render the one-row status banner shown once the session settles (#950):
/// how the underlying run ended (`settled_from`) plus any linked PR. Sits
/// between the transcript and the keybar; the chat input stays active below.
pub(super) fn draw_settled_banner(f: &mut Frame, area: Rect, theme: &Theme, text: &str) {
    let line = Line::from(vec![
        Span::styled("─ ", Style::default().fg(theme.border_inactive)),
        Span::styled(text.to_string(), Style::default().fg(theme.accent_info)),
        Span::raw(" "),
    ]);
    let used: usize = line.spans.iter().map(|s| s.content.chars().count()).sum();
    let fill = (area.width as usize).saturating_sub(used);
    let mut spans = line.spans;
    if fill > 0 {
        spans.push(Span::styled(
            "─".repeat(fill),
            Style::default().fg(theme.border_inactive),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Render the terminated banner in place of the input pane.
pub(super) fn draw_terminated_banner(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    reason: Option<&CloseReason>,
) {
    let detail = match reason {
        Some(CloseReason::UserQuit) => "user quit",
        Some(CloseReason::AgentFailure { .. }) => "agent failure",
        None => "closed",
    };
    let block = theme.styled_block("Terminated", true);
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("Session terminated ({detail}). Press any key to return to Issues."),
            Style::default().fg(theme.text_secondary),
        )))
        .alignment(Alignment::Center),
        inner,
    );
}

/// Render the async-teardown in-flight banner in place of the input pane
/// (#941). The wipe runs off-thread; this keeps the wait visible (and the UI
/// responsive) instead of freezing the frame.
pub(super) fn draw_teardown_banner(f: &mut Frame, area: Rect, theme: &Theme, spinner_tick: usize) {
    let nerd = crate::icon_mode::use_nerd_font();
    let spinner = crate::tui::spinner::graph_node_frame(spinner_tick / 3, nerd);
    let block = theme.styled_block("Closing", true);
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{spinner} quitting — wiping worktree…"),
            Style::default().fg(theme.text_secondary),
        )))
        .alignment(Alignment::Center),
        inner,
    );
}
