//! Cost totals that stay honest when some sessions ran on a model maestro
//! cannot price (#1155). A raw `${:.2}` of the summed `cost_usd` prints
//! `$0.00` for such sessions, as if they were free (#1755).

use super::types::Session;

/// True when the session's cost is unknown: an unpriced model and no
/// total reported by the agent. Same rule as [`Session::cost_display`].
pub fn cost_is_unknown(s: &Session) -> bool {
    s.cost_unknown && s.cost_usd <= 0.0
}

/// How many of `sessions` have an unknown cost.
pub fn unpriced_count<'a>(sessions: impl IntoIterator<Item = &'a Session>) -> usize {
    sessions.into_iter().filter(|s| cost_is_unknown(s)).count()
}

/// `$1.23` when every session is priced; `$?` when nothing priced was
/// spent and some session is unpriced; `$1.23 + $?` when both.
pub fn total_cost_display(priced_usd: f64, unpriced: usize) -> String {
    match unpriced {
        0 => format!("${priced_usd:.2}"),
        _ if priced_usd <= 0.0 => "$?".to_string(),
        _ => format!("${priced_usd:.2} + $?"),
    }
}

/// One line telling the operator why a total carries `$?`; `None` when
/// every session is priced.
pub fn unpriced_note(unpriced: usize) -> Option<String> {
    match unpriced {
        0 => None,
        1 => Some(
            "1 session ran on a model maestro has no price for: its cost is unknown and budget limits do not apply to it.".to_string(),
        ),
        n => Some(format!(
            "{n} sessions ran on models maestro has no price for: their cost is unknown and budget limits do not apply to them."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(cost_usd: f64, cost_unknown: bool) -> Session {
        let mut s = Session::new("p".into(), "glm-4.5-air".into(), "vibe".into(), None, None);
        s.cost_usd = cost_usd;
        s.cost_unknown = cost_unknown;
        s
    }

    #[test]
    fn unpriced_session_without_reported_total_is_unknown() {
        assert!(cost_is_unknown(&session(0.0, true)));
        assert!(!cost_is_unknown(&session(0.4, true)), "agent total wins");
        assert!(!cost_is_unknown(&session(0.0, false)), "a real $0.00");
    }

    #[test]
    fn unpriced_count_counts_only_unknown_costs() {
        let all = [session(0.0, true), session(0.4, true), session(0.0, false)];
        assert_eq!(unpriced_count(&all), 1);
    }

    #[test]
    fn total_cost_display_never_shows_zero_for_unknown_spend() {
        assert_eq!(total_cost_display(0.0, 0), "$0.00");
        assert_eq!(total_cost_display(1.234, 0), "$1.23");
        assert_eq!(total_cost_display(0.0, 2), "$?");
        assert_eq!(total_cost_display(0.15, 1), "$0.15 + $?");
    }

    #[test]
    fn unpriced_note_only_when_some_session_is_unpriced() {
        assert_eq!(unpriced_note(0), None);
        assert!(
            unpriced_note(1)
                .unwrap()
                .starts_with("1 session ran on a model")
        );
        assert!(
            unpriced_note(3)
                .unwrap()
                .starts_with("3 sessions ran on models")
        );
    }
}
