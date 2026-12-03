//! Render-time highlight engine for input text (#964).
//!
//! [`highlight`] turns raw text into styled lines: `#NNN` issue refs (through
//! [`crate::tui::issue_refs`]), `@mention`s, and a small markdown subset.
//! It only styles; the stored text stays raw and every character is kept.
//! Pure: no terminal, no IO.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::tui::issue_refs::extract_issue_refs;
use crate::tui::theme::Theme;

/// Which layers [`highlight`] applies. Each one toggles on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSet {
    pub refs: bool,
    pub mentions: bool,
    pub markdown: bool,
}

impl HighlightSet {
    /// Every layer on.
    pub const ALL: Self = Self {
        refs: true,
        mentions: true,
        markdown: true,
    };
}

/// Style `text` line by line (split on `\n`). Joining a line's spans gives
/// the input line back. Code spans are literal: refs and mentions inside them
/// are never styled, even with the markdown layer off.
pub fn highlight(text: &str, theme: &Theme, set: HighlightSet) -> Vec<Line<'static>> {
    text.split('\n')
        .map(|line| highlight_line(line, theme, set))
        .collect()
}

fn highlight_line(line: &str, t: &Theme, set: HighlightSet) -> Line<'static> {
    let mut out = Vec::new();
    let mut base = Style::default().fg(t.text_primary);
    let mut rest = line;
    if set.markdown {
        if let Some(n) = heading_marker_len(line) {
            base = base.fg(t.accent_info).add_modifier(Modifier::BOLD);
            push(&mut out, &line[..n], base);
            rest = &line[n..];
        } else if let Some(n) = list_marker_len(line) {
            push(&mut out, &line[..n], Style::default().fg(t.text_secondary));
            rest = &line[n..];
        }
    }
    inline(rest, base, t, set, &mut out);
    Line::from(out)
}

/// `# ` .. `###### ` at line start.
fn heading_marker_len(line: &str) -> Option<usize> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    ((1..=6).contains(&hashes) && line[hashes..].starts_with(' ')).then_some(hashes + 1)
}

/// Optional indent, then `-`, `*` or `+`, then a space.
fn list_marker_len(line: &str) -> Option<usize> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let rest = &line[indent..];
    let marker = rest.starts_with(['-', '*', '+']) && rest[1..].starts_with(' ');
    marker.then_some(indent + 2)
}

#[derive(Clone, Copy)]
enum Kind {
    Code,
    Bold,
    Italic,
    Link,
}

/// A delimited span at the start of `rest`: (kind, open, inner, close) lengths.
/// `None` when the closing marker is missing, so unterminated markers stay plain.
fn span_at(rest: &str, markdown: bool) -> Option<(Kind, usize, usize, usize)> {
    let closed = |open: usize, close: &str| {
        rest[open..]
            .find(close)
            .filter(|&n| n > 0)
            .map(|n| (open, n, close.len()))
    };
    let (kind, (open, inner, close)) = if rest.starts_with('`') {
        (Kind::Code, closed(1, "`")?)
    } else if !markdown {
        return None;
    } else if rest.starts_with("**") {
        (Kind::Bold, closed(2, "**")?)
    } else if rest.starts_with('*') && !rest[1..].starts_with(' ') {
        (Kind::Italic, closed(1, "*")?)
    } else if rest.starts_with('[') {
        let (_, text, _) = closed(1, "](")?;
        let url = rest[1 + text + 2..].find(')')?;
        (Kind::Link, (1, text, 2 + url + 1))
    } else {
        return None;
    };
    Some((kind, open, inner, close))
}

fn inline(text: &str, base: Style, t: &Theme, set: HighlightSet, out: &mut Vec<Span<'static>>) {
    let muted = Style::default().fg(t.text_muted);
    let (mut start, mut i) = (0, 0);
    while i < text.len() {
        let Some((kind, open, inner, close)) = span_at(&text[i..], set.markdown) else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        leaf(&text[start..i], base, t, set, out);
        let (o, b, c) = (i + open, i + open + inner, i + open + inner + close);
        if !set.markdown {
            // Code span with the markdown layer off: literal, unstyled.
            push(out, &text[i..c], base);
        } else {
            push(out, &text[i..o], muted);
            // Bodies go back through `inline`, so a code span nested in bold,
            // italic or link text stays literal too.
            let body = match kind {
                Kind::Code => {
                    push(out, &text[o..b], base.fg(t.accent_warning));
                    None
                }
                Kind::Bold => Some(base.add_modifier(Modifier::BOLD)),
                Kind::Italic => Some(base.add_modifier(Modifier::ITALIC)),
                Kind::Link => Some(base.fg(t.accent_info).add_modifier(Modifier::UNDERLINED)),
            };
            if let Some(style) = body {
                inline(&text[o..b], style, t, set, out);
            }
            push(out, &text[b..c], muted);
        }
        (start, i) = (c, c);
    }
    leaf(&text[start..], base, t, set, out);
}

/// Plain text: style issue refs and mentions, the rest in `base`.
fn leaf(text: &str, base: Style, t: &Theme, set: HighlightSet, out: &mut Vec<Span<'static>>) {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    if set.refs {
        ranges.extend(extract_issue_refs(text).iter().map(|r| (r.start, r.end)));
    }
    if set.mentions {
        ranges.extend(mentions(text));
    }
    ranges.sort_unstable();
    let ident = base.patch(
        Style::default()
            .fg(t.accent_identifier)
            .add_modifier(Modifier::BOLD),
    );
    let mut last = 0;
    for (start, end) in ranges {
        push(out, &text[last..start], base);
        push(out, &text[start..end], ident);
        last = end;
    }
    push(out, &text[last..], base);
}

/// `@name` / `@team-core` byte ranges. Rejected like `C#` in `issue_refs`: an
/// `@` right after a word char (any script), `.`, `-` or `+` (`email@host`,
/// `café@host`, `a.b@host`), a
/// name that does not start alphanumeric, or one followed by `_` or `@`.
fn mentions(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].find('@') {
        let at = i + off;
        let mut end = at + 1;
        while end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'-') {
            end += 1;
        }
        while end > at + 1 && b[end - 1] == b'-' {
            end -= 1;
        }
        // A char, not a byte: `café@host` ends its local part in a multi-byte char.
        let prev_ok = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '+' | '@'));
        let name_ok = end > at + 1 && b[at + 1].is_ascii_alphanumeric();
        let next_ok = end == b.len() || !matches!(b[end], b'_' | b'@');
        if prev_ok && name_ok && next_ok {
            found.push((at, end));
        }
        i = end;
    }
    found
}

fn push(out: &mut Vec<Span<'static>>, text: &str, style: Style) {
    if !text.is_empty() {
        out.push(Span::styled(text.to_string(), style));
    }
}

#[cfg(test)]
#[path = "highlight_tests.rs"]
mod tests;
