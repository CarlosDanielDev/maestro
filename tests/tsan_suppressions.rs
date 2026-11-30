//! Guardrails for the weekly ThreadSanitizer suppressions (#1446).
//!
//! The list in `ci/tsan.supp` must stay minimal: one entry per known
//! tokio-internal false positive, each carrying an upstream reference.
//! A growing list is how TSan coverage dies, so this test locks the
//! invariants the weekly job relies on.

use std::path::Path;

fn supp_text() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/tsan.supp");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn tsan_suppressions_name_exactly_one_symbol_each() {
    let text = supp_text();
    let race_lines = text
        .lines()
        .filter(|l| l.starts_with("race:"))
        .collect::<Vec<_>>();
    assert_eq!(
        race_lines.len(),
        1,
        "ci/tsan.supp must name exactly one symbol, got: {race_lines:?}"
    );
    let symbol = race_lines[0].strip_prefix("race:").unwrap();
    assert!(
        !symbol.contains(char::is_whitespace),
        "suppression must name a single symbol: {symbol}"
    );
}

#[test]
fn tsan_suppressions_carry_an_upstream_link() {
    let text = supp_text();
    assert!(
        text.lines()
            .any(|l| l.starts_with('#') && l.contains("https://github.com/")),
        "ci/tsan.supp must comment the upstream reference next to the entry:\n{text}"
    );
}
