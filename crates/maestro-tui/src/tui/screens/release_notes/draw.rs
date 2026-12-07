use super::ReleaseNotesScreen;
use crate::tui::markdown::render_markdown;
use crate::tui::theme::Theme;
use ratatui::{Frame, layout::Rect, style::Style, widgets::Paragraph};

pub fn draw_release_notes(
    screen: &mut ReleaseNotesScreen,
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
) {
    let block = theme
        .styled_block("Release Notes", false)
        .border_style(Style::default().fg(theme.accent_info));
    let inner = block.inner(area);

    // Re-wrap on resize (§02.24 audit #10): the cache holds one width.
    if screen.cached_content.is_none() || screen.cached_width != inner.width {
        let source = drop_empty_sections(screen.source);
        let content = render_markdown(&source, theme, inner.width);
        screen.total_lines = content.lines.len() as u16;
        let first_version = content.lines.iter().position(|l| {
            let text: String = l.spans.iter().map(|s| s.content.as_ref()).collect();
            text.starts_with("## [")
        });
        if screen.cached_content.is_none() {
            // Open on the newest release (#1687): skip the preamble and any
            // sections left empty. Home still jumps back to the file start.
            screen.scroll_offset = first_version
                .map(|i| i as u16)
                .unwrap_or(0)
                .min(screen.total_lines.saturating_sub(1));
        }
        screen.cached_content = Some(content);
        screen.cached_width = inner.width;
        screen.scroll_offset = screen
            .scroll_offset
            .min(screen.total_lines.saturating_sub(1));
    }

    let paragraph = if let Some(ref content) = screen.cached_content {
        Paragraph::new(content.clone())
            .scroll((screen.scroll_offset, 0))
            .block(block)
    } else {
        Paragraph::new("Loading...").block(block)
    };

    f.render_widget(paragraph, area);
}

/// Strip the preamble and any heading with an empty body, so the screen
/// opens on real release notes (#1687). A section runs from its `## [`
/// heading to the next `## [` heading; it is dropped when nothing but blank
/// lines follows it (e.g. an empty `[Unreleased]`). The preamble is
/// everything before the first `## [`.
fn drop_empty_sections(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    // Buffer one `## [..]` section (heading + body) until we know it has
    // content; emit it only then, so an empty `[Unreleased]` disappears.
    let mut section: Option<(String, Vec<&str>, bool)> = None;
    for line in source.lines() {
        if line.starts_with("## [") {
            if let Some((heading, body, has_content)) = section.take()
                && has_content
            {
                out.push_str(&heading);
                out.push('\n');
                for l in body {
                    out.push_str(l);
                    out.push('\n');
                }
            }
            section = Some((line.to_string(), Vec::new(), false));
        } else if let Some((_, body, has_content)) = section.as_mut() {
            if !line.trim().is_empty() {
                *has_content = true;
            }
            body.push(line);
        } else {
            // Preamble or a non-version top section (e.g. `# Changelog`)
            // before any `## [`: keep it; the scroll lands past it.
            out.push_str(line);
            out.push('\n');
        }
    }
    if let Some((heading, body, has_content)) = section
        && has_content
    {
        out.push_str(&heading);
        out.push('\n');
        for l in body {
            out.push_str(l);
            out.push('\n');
        }
    }
    out
}

/// Footer hints (#1258).
pub(super) fn footer_hints() -> Vec<(&'static str, &'static str)> {
    vec![
        ("j/k", "Scroll"),
        ("PgDn/PgUp", "Page"),
        ("Home/End", "Jump"),
        ("Esc", "Back"),
    ]
}
