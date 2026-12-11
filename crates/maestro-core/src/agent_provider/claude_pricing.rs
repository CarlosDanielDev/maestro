//! Per-model Anthropic pricing for Claude provider cost computation.
//!
//! Rates are USD per million tokens, sourced from <https://www.anthropic.com/pricing>.
//! Each row carries its own cache-read and cache-write rate as first-class
//! fields so the schema mirrors Anthropic's published table instead of hiding
//! a constant multiplier inside the computation (#771).
//!
//! The lookup picks by family *and* version (#1756): a bare alias (`opus`,
//! `sonnet`, `haiku`, optionally with a `[1m]` suffix) is the current model of
//! that family; a versioned id (`claude-opus-4-7`) gets its own row. An id
//! with no version (`claude-opus-latest`) or a version newer than any row
//! (`claude-opus-6`) is priced as the current model of its family.
//!
//! Updates: edit the per-model constants below + run
//! `cargo test --lib claude_pricing` to refresh the assertions.
use crate::session::types::TokenUsage;

#[derive(Debug, Clone, Copy)]
struct ClaudeModelPrice {
    input_per_mtok: f64,
    output_per_mtok: f64,
    cache_read_per_mtok: f64,
    cache_write_per_mtok: f64,
}

const fn price(input: f64, output: f64, cache_read: f64, cache_write: f64) -> ClaudeModelPrice {
    ClaudeModelPrice {
        input_per_mtok: input,
        output_per_mtok: output,
        cache_read_per_mtok: cache_read,
        cache_write_per_mtok: cache_write,
    }
}

// Source: https://www.anthropic.com/pricing, checked 2026-12-07
// (owner-approved table in #1756). Cache write = the 5-minute rate.
const OPUS_5_5: ClaudeModelPrice = price(4.0, 20.0, 0.20, 5.0);
const OPUS_4_5_TO_5: ClaudeModelPrice = price(5.0, 25.0, 0.50, 6.25);
const SONNET_5_5: ClaudeModelPrice = price(2.0, 10.0, 0.10, 2.50);
const SONNET_5: ClaudeModelPrice = price(2.0, 10.0, 0.20, 2.50);
const SONNET_4_X: ClaudeModelPrice = price(3.0, 15.0, 0.30, 3.75);
// Haiku 5.5 is tiered by prompt size. A usage frame carries no prompt size,
// so this is the prompts <= 100K tier.
const HAIKU_5_5: ClaudeModelPrice = price(0.10, 0.50, 0.01, 0.125);
const HAIKU_4_5: ClaudeModelPrice = price(1.0, 5.0, 0.10, 1.25);

// Older versions not in the table above (Opus 4 / 4.1, Haiku 3.x) keep the
// prices maestro already used for them.
const OPUS_4_X: ClaudeModelPrice = price(15.0, 75.0, 1.50, 18.75);
const HAIKU_3_X: ClaudeModelPrice = price(0.80, 4.0, 0.08, 1.00);

/// Version of the current model of each family (aliases, unversioned ids
/// and versions newer than any row resolve to it).
const CURRENT_VERSION: (u32, u32) = (5, 5);

fn price_for(model: &str) -> Option<ClaudeModelPrice> {
    let base = model.split('[').next().unwrap_or(model);
    let family = ["opus", "sonnet", "haiku"]
        .into_iter()
        .find(|family| base.contains(family))?;
    let before_family = base.split(family).next().unwrap_or("");
    let version = match family_version(base, family) {
        // Newer than any row: price as the current model until the table
        // catches up, not as the oldest row.
        Some(version) if version > CURRENT_VERSION => CURRENT_VERSION,
        Some(version) => version,
        // Pre-4 ids put the version before the family (`claude-3-5-sonnet-…`).
        None if before_family.bytes().any(|b| b.is_ascii_digit()) => (3, 0),
        // Alias or no version (`opus`, `claude-opus-latest`): current model.
        None => CURRENT_VERSION,
    };
    Some(match (family, version) {
        ("opus", (5, 5)) => OPUS_5_5,
        ("opus", (5, 0) | (4, 5..=8)) => OPUS_4_5_TO_5,
        ("opus", _) => OPUS_4_X,
        ("sonnet", (5, 5)) => SONNET_5_5,
        ("sonnet", (5, 0)) => SONNET_5,
        ("sonnet", _) => SONNET_4_X,
        ("haiku", (5, 5)) => HAIKU_5_5,
        ("haiku", (4, 5)) => HAIKU_4_5,
        _ => HAIKU_3_X,
    })
}

/// `(major, minor)` from the segments after the family name:
/// `claude-opus-4-7` → `(4, 7)`, `claude-opus-4-20250514` → `(4, 0)`.
/// Segments longer than two digits are date stamps, not versions.
fn family_version(base: &str, family: &str) -> Option<(u32, u32)> {
    let (_, rest) = base.split_once(&format!("{family}-"))?;
    let mut parts = rest
        .split('-')
        .map(|part| part.parse::<u32>().ok().filter(|_| part.len() <= 2));
    let major = parts.next().flatten()?;
    let minor = parts.next().flatten().unwrap_or(0);
    Some((major, minor))
}

/// `StreamEvent::Warning.code` the parser emits when a usage frame comes
/// from a model this table cannot price (#1155). `ManagedSession` marks the
/// session `cost_unknown`; the TUI surfaces the warning once per session.
pub const UNPRICED_MODEL_CODE: &str = "unpriced_model";

/// Operator-facing text for [`UNPRICED_MODEL_CODE`].
pub fn unpriced_model_warning(model: &str) -> String {
    format!(
        "maestro has no price for model `{model}`: cost is unknown and budget limits do not apply to it"
    )
}

/// USD cost for a single `usage` snapshot. `None` when the model is not in
/// the price table — the cost is unknown, not zero (#1155).
pub fn compute_cost(model: &str, usage: &TokenUsage) -> Option<f64> {
    let p = price_for(model)?;
    let per_mtok = 1_000_000.0;
    Some(
        (usage.input_tokens as f64 * p.input_per_mtok
            + usage.output_tokens as f64 * p.output_per_mtok
            + usage.cache_read_tokens as f64 * p.cache_read_per_mtok
            + usage.cache_creation_tokens as f64 * p.cache_write_per_mtok)
            / per_mtok,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(input: u64, output: u64, cache_read: u64, cache_create: u64) -> TokenUsage {
        TokenUsage {
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_creation_tokens: cache_create,
        }
    }

    fn priced(model: &str, usage: &TokenUsage) -> f64 {
        compute_cost(model, usage).expect("model must be priced")
    }

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// USD for 1M tokens of each kind: (input, output, cache read, cache write).
    fn per_mtok(model: &str) -> (f64, f64, f64, f64) {
        (
            priced(model, &usage(1_000_000, 0, 0, 0)),
            priced(model, &usage(0, 1_000_000, 0, 0)),
            priced(model, &usage(0, 0, 1_000_000, 0)),
            priced(model, &usage(0, 0, 0, 1_000_000)),
        )
    }

    fn assert_price(model: &str, expected: (f64, f64, f64, f64)) {
        let got = per_mtok(model);
        assert!(
            approx_eq(got.0, expected.0)
                && approx_eq(got.1, expected.1)
                && approx_eq(got.2, expected.2)
                && approx_eq(got.3, expected.3),
            "{model}: got {got:?}, expected {expected:?}"
        );
    }

    #[test]
    fn opus_price_matches_current_list() {
        // #1756: `opus` (the default model) and Opus 5.5 cost 4/20 per MTok.
        for model in ["opus", "opus[1m]", "claude-opus-5-5", "claude-opus-5-5[1m]"] {
            assert_price(model, (4.0, 20.0, 0.20, 5.0));
        }
        // 1M in + 1M out → $24, not the Opus 4 $90.
        let cost = priced("opus", &usage(1_000_000, 1_000_000, 0, 0));
        assert!(approx_eq(cost, 24.0), "default opus cost: {cost}");
        for model in [
            "claude-opus-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-opus-4-5-20251101",
        ] {
            assert_price(model, (5.0, 25.0, 0.50, 6.25));
        }
    }

    #[test]
    fn sonnet_haiku_price_matches_current_list() {
        for model in ["sonnet", "claude-sonnet-5-5"] {
            assert_price(model, (2.0, 10.0, 0.10, 2.50));
        }
        assert_price("claude-sonnet-5", (2.0, 10.0, 0.20, 2.50));
        for model in ["claude-sonnet-4-6", "claude-sonnet-4-5-20250929"] {
            assert_price(model, (3.0, 15.0, 0.30, 3.75));
        }
        // Haiku 5.5: the ≤ 100K-prompt tier (usage carries no prompt size).
        for model in ["haiku", "claude-haiku-5-5"] {
            assert_price(model, (0.10, 0.50, 0.01, 0.125));
        }
        assert_price("claude-haiku-4-5-20251001", (1.0, 5.0, 0.10, 1.25));
    }

    #[test]
    fn newer_or_unversioned_ids_use_current_row() {
        // A version newer than any row, or no version at all, is priced as
        // the current model of its family — not the oldest row.
        for model in ["claude-opus-6", "claude-opus", "claude-opus-latest"] {
            assert_price(model, (4.0, 20.0, 0.20, 5.0));
        }
        for model in ["claude-sonnet-7-0", "claude-sonnet", "claude-sonnet-latest"] {
            assert_price(model, (2.0, 10.0, 0.10, 2.50));
        }
        for model in ["claude-haiku-6-1", "claude-haiku", "claude-haiku-latest"] {
            assert_price(model, (0.10, 0.50, 0.01, 0.125));
        }
        // Known older versions keep their own rows.
        assert_price("claude-opus-4-1-20250805", (15.0, 75.0, 1.50, 18.75));
        assert_price("claude-3-5-sonnet-20241022", (3.0, 15.0, 0.30, 3.75));
        assert_price("claude-3-5-haiku-20241022", (0.80, 4.0, 0.08, 1.00));
    }

    #[test]
    fn opus_pricing_matches_published_rates() {
        // 1M input + 1M output → 5 + 25 = $30 for Opus 4.7.
        let cost = priced("claude-opus-4-7", &usage(1_000_000, 1_000_000, 0, 0));
        assert!(approx_eq(cost, 30.0), "opus baseline cost: {cost}");
    }

    #[test]
    fn sonnet_pricing_matches_published_rates() {
        // 1M input + 1M output → 3 + 15 = $18 for Sonnet 4.x.
        let cost = priced("claude-sonnet-4-6", &usage(1_000_000, 1_000_000, 0, 0));
        assert!(approx_eq(cost, 18.0), "sonnet baseline cost: {cost}");
    }

    #[test]
    fn haiku_pricing_matches_published_rates() {
        // 1M input + 1M output → 1 + 5 = $6 for Haiku 4.5.
        let cost = priced(
            "claude-haiku-4-5-20251001",
            &usage(1_000_000, 1_000_000, 0, 0),
        );
        assert!(approx_eq(cost, 6.0), "haiku baseline cost: {cost}");
    }

    #[test]
    fn cache_read_uses_10pct_of_input_rate_for_sonnet() {
        // 1M cache-read tokens at Sonnet rate → 0.30 = 10% of 3.00.
        let cost = priced("claude-sonnet-4-6", &usage(0, 0, 1_000_000, 0));
        assert!(
            approx_eq(cost, 0.30),
            "sonnet cache-read should be 10% of input: {cost}"
        );
    }

    #[test]
    fn cache_read_uses_10pct_of_input_rate_for_opus() {
        // 1M cache-read tokens at Opus 4.7 rate → 0.50 = 10% of 5.00.
        let cost = priced("claude-opus-4-7", &usage(0, 0, 1_000_000, 0));
        assert!(
            approx_eq(cost, 0.50),
            "opus cache-read should be 10% of input: {cost}"
        );
    }

    #[test]
    fn cache_write_uses_125pct_of_input_rate_for_sonnet() {
        // 1M cache-write tokens at Sonnet rate → 3.75 = 125% of 3.00.
        let cost = priced("claude-sonnet-4-6", &usage(0, 0, 0, 1_000_000));
        assert!(
            approx_eq(cost, 3.75),
            "sonnet cache-write should be 125% of input: {cost}"
        );
    }

    #[test]
    fn unpriced_model_returns_none_not_zero() {
        // #1155: a model maestro cannot price (Claude Code routed to z.ai)
        // must surface as "unknown", never as a free $0.00.
        assert_eq!(
            compute_cost("glm-5.3", &usage(1_000_000, 1_000_000, 0, 0)),
            None
        );
        assert_eq!(compute_cost("glm-5.3[1m]", &usage(100, 50, 0, 0)), None);
    }

    #[test]
    fn unpriced_model_warning_names_model_and_budget() {
        let msg = unpriced_model_warning("glm-5.3");
        assert!(msg.contains("glm-5.3"), "must name the model: {msg}");
        assert!(msg.contains("budget"), "must mention budget limits: {msg}");
    }

    #[test]
    fn zero_usage_returns_zero() {
        let cost = priced("claude-sonnet-4-6", &usage(0, 0, 0, 0));
        assert!(approx_eq(cost, 0.0));
    }

    #[test]
    fn fixture_transcript_recorded_assistant_frame_costs() {
        // Recorded numbers from a real Sonnet 4.6 turn:
        //   cache_creation=1_000, cache_read=5_000, input=200, output=400.
        //
        //   input         200    × 3.00  / 1e6 = 0.0006
        //   output        400    × 15.00 / 1e6 = 0.006
        //   cache_read   5_000   × 0.30  / 1e6 = 0.0015
        //   cache_write  1_000   × 3.75  / 1e6 = 0.00375
        //   total                              = 0.01185
        let cost = priced(
            "claude-sonnet-4-6",
            &TokenUsage {
                input_tokens: 200,
                output_tokens: 400,
                cache_read_tokens: 5_000,
                cache_creation_tokens: 1_000,
            },
        );
        assert!(
            approx_eq(cost, 0.011_85),
            "fixture cost mismatch: {cost} (expected 0.01185)"
        );
    }
}
