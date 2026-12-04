use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::*;

fn theme() -> Theme {
    Theme::dark()
}

const REFS: HighlightSet = HighlightSet {
    refs: true,
    mentions: false,
    markdown: false,
};
const MENTIONS: HighlightSet = HighlightSet {
    refs: false,
    mentions: true,
    markdown: false,
};
const MARKDOWN: HighlightSet = HighlightSet {
    refs: false,
    mentions: false,
    markdown: true,
};
const NONE: HighlightSet = HighlightSet {
    refs: false,
    mentions: false,
    markdown: false,
};

fn plain(t: &Theme) -> Style {
    Style::default().fg(t.text_primary)
}

fn ident(t: &Theme) -> Style {
    plain(t)
        .fg(t.accent_identifier)
        .add_modifier(Modifier::BOLD)
}

/// The span whose text is exactly `content`, on any line.
fn span<'a>(lines: &'a [Line<'static>], content: &str) -> Option<&'a Span<'static>> {
    lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .find(|s| s.content == content)
}

fn joined(line: &Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn highlight_returns_styled_lines() {
    let t = theme();
    let text = "fix #42 for @carlos\n**done**";
    let lines = highlight(text, &t, HighlightSet::ALL);

    assert_eq!(lines.len(), 2, "one Line per \\n-separated line");
    assert_eq!(joined(&lines[0]), "fix #42 for @carlos");
    assert_eq!(joined(&lines[1]), "**done**", "markers stay in the text");
    assert_eq!(span(&lines, "#42").map(|s| s.style), Some(ident(&t)));
    assert_eq!(span(&lines, "@carlos").map(|s| s.style), Some(ident(&t)));
    assert!(
        span(&lines, "done").is_some_and(|s| s.style.add_modifier.contains(Modifier::BOLD)),
        "bold body"
    );
    // Same input, same output: no hidden state.
    assert_eq!(lines, highlight(text, &t, HighlightSet::ALL));
}

#[test]
fn highlight_refs_reject_false_positives() {
    let t = theme();
    let (p, i) = (plain(&t), ident(&t));
    let cases: [(&str, Vec<Span<'static>>); 4] = [
        (
            "fix #42 now",
            vec![
                Span::styled("fix ", p),
                Span::styled("#42", i),
                Span::styled(" now", p),
            ],
        ),
        (
            "#1 and #2",
            vec![
                Span::styled("#1", i),
                Span::styled(" and ", p),
                Span::styled("#2", i),
            ],
        ),
        (
            "C# and F#123 and var_#5 and #007 and (#9)",
            vec![
                Span::styled("C# and F#123 and var_#5 and #007 and (", p),
                Span::styled("#9", i),
                Span::styled(")", p),
            ],
        ),
        ("no refs here", vec![Span::styled("no refs here", p)]),
    ];
    for (text, want) in cases {
        let lines = highlight(text, &t, REFS);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spans, want, "text: {text}");
    }
}

#[test]
fn highlight_mentions_reject_false_positives() {
    let t = theme();
    let lines = highlight("ping @carlos and @team-core", &t, MENTIONS);
    assert_eq!(span(&lines, "@carlos").map(|s| s.style), Some(ident(&t)));
    assert_eq!(span(&lines, "@team-core").map(|s| s.style), Some(ident(&t)));

    for text in [
        "mail email@host now",
        "a.b@host",
        "x_@name",
        "run `@carlos` in code",
        "just @ alone",
        "mail café@host now",
        "**see `#5` and `@carlos`**",
        "*see `@carlos`*",
        "[see `#5`](u)",
    ] {
        for set in [MENTIONS, HighlightSet::ALL] {
            let lines = highlight(text, &t, set);
            // Turning refs and mentions on must change nothing here.
            let without = HighlightSet {
                refs: false,
                mentions: false,
                ..set
            };
            assert_eq!(
                lines,
                highlight(text, &t, without),
                "no ref or mention in {text:?} ({set:?})"
            );
            assert_eq!(joined(&lines[0]), text);
        }
    }
}

#[test]
fn highlight_markdown_spans() {
    let t = theme();
    let has = |lines: &[Line<'static>], c: &str, m: Modifier| {
        span(lines, c).is_some_and(|s| s.style.add_modifier.contains(m))
    };

    let l = highlight("**b** *i* `c` [docs](https://x.y)", &t, MARKDOWN);
    assert_eq!(joined(&l[0]), "**b** *i* `c` [docs](https://x.y)");
    assert!(has(&l, "b", Modifier::BOLD), "{l:?}");
    assert!(has(&l, "i", Modifier::ITALIC), "{l:?}");
    assert_eq!(
        span(&l, "c").and_then(|s| s.style.fg),
        Some(t.accent_warning)
    );
    assert!(has(&l, "docs", Modifier::UNDERLINED), "{l:?}");
    assert_eq!(
        span(&l, "docs").and_then(|s| s.style.fg),
        Some(t.accent_info)
    );
    assert_eq!(span(&l, "**").and_then(|s| s.style.fg), Some(t.text_muted));

    // Adjacent spans.
    let l = highlight("**a***b*`c`", &t, MARKDOWN);
    assert_eq!(joined(&l[0]), "**a***b*`c`");
    assert!(has(&l, "a", Modifier::BOLD), "{l:?}");
    assert!(has(&l, "b", Modifier::ITALIC), "{l:?}");
    assert_eq!(
        span(&l, "c").and_then(|s| s.style.fg),
        Some(t.accent_warning)
    );

    // Heading and list marker.
    let l = highlight("# Title\n- item\n  * nested", &t, MARKDOWN);
    assert!(
        l[0].spans
            .iter()
            .all(|s| s.style.fg == Some(t.accent_info)
                && s.style.add_modifier.contains(Modifier::BOLD)),
        "{l:?}"
    );
    assert_eq!(
        span(&l, "- ").and_then(|s| s.style.fg),
        Some(t.text_secondary)
    );
    assert_eq!(
        span(&l, "  * ").and_then(|s| s.style.fg),
        Some(t.text_secondary)
    );
    assert_eq!(span(&l, "item").map(|s| s.style), Some(plain(&t)));

    // Unterminated markers degrade to plain text.
    for text in [
        "**open", "*open", "`open", "[open](x", "[open]", "#nospace", "-nospace",
    ] {
        let l = highlight(text, &t, MARKDOWN);
        assert_eq!(l[0].spans, vec![Span::styled(text.to_string(), plain(&t))]);
    }
}

#[test]
fn highlight_set_toggles_layers() {
    let t = theme();
    let text = "**#7** @carlos";
    let is_ident = |set, c| {
        span(&highlight(text, &t, set), c).map(|s| s.style.fg) == Some(Some(t.accent_identifier))
    };
    let is_bold_body = |set| {
        span(&highlight(text, &t, set), "**").is_some_and(|s| s.style.fg == Some(t.text_muted))
    };

    assert!(is_ident(REFS, "#7") && !is_ident(REFS, "@carlos") && !is_bold_body(REFS));
    assert!(!is_ident(MENTIONS, "#7") && is_ident(MENTIONS, "@carlos") && !is_bold_body(MENTIONS));
    assert!(is_bold_body(MARKDOWN));
    assert!(is_ident(HighlightSet::ALL, "#7") && is_ident(HighlightSet::ALL, "@carlos"));

    let l = highlight(text, &t, NONE);
    assert_eq!(l[0].spans, vec![Span::styled(text.to_string(), plain(&t))]);
}
