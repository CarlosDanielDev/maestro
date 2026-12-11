//! `ds::money` (#1251): the one dollar formatter for the TUI
//! (`docs/design-system/index.html` §02.14). Never prints `$-0.00` or
//! `$0.0000`.

use crate::budget::sanitize::sanitize_cost;

/// `$12.40`, `$0.00`, `<$0.01` for a positive amount under one cent, and
/// `$?` when the cost is unknown (`None`: unpriced model). NaN, infinity,
/// negatives and `-0.0` print as `$0.00`; the reason is in
/// `docs/design-system/decisions.md` (2026-12-02).
pub fn money(usd: Option<f64>) -> String {
    let Some(usd) = usd else {
        return "$?".to_string();
    };
    let usd = sanitize_cost(usd);
    if usd > 0.0 && usd < 0.01 {
        "<$0.01".to_string()
    } else {
        format!("${usd:.2}")
    }
}

/// A total over sessions where `unpriced` of them have an unknown cost
/// (#1755): `$?` when nothing priced was spent, `$6.42 + $?` when both,
/// plain [`money`] when every session is priced. Never `$0.00` for spend
/// maestro cannot price.
pub fn money_total(spent: f64, unpriced: usize) -> String {
    match unpriced {
        0 => money(Some(spent)),
        _ if sanitize_cost(spent) <= 0.0 => money(None),
        _ => format!("{} + {}", money(Some(spent)), money(None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_total_never_reads_zero_for_unknown_spend() {
        assert_eq!(money_total(6.42, 0), "$6.42");
        assert_eq!(money_total(0.0, 0), "$0.00");
        assert_eq!(money_total(0.0, 2), "$?");
        assert_eq!(money_total(6.42, 1), "$6.42 + $?");
        assert_eq!(money_total(0.004, 1), "<$0.01 + $?");
    }

    #[test]
    fn money_formats() {
        let cases = [
            (Some(0.0), "$0.00"),
            (Some(-0.0), "$0.00"),
            (Some(f64::NAN), "$0.00"),
            (Some(f64::INFINITY), "$0.00"),
            (Some(-3.5), "$0.00"),
            (Some(0.004), "<$0.01"),
            (Some(0.01), "$0.01"),
            (Some(12.4), "$12.40"),
            (None, "$?"),
        ];
        for (usd, expected) in cases {
            assert_eq!(money(usd), expected, "{usd:?}");
        }
    }
}
