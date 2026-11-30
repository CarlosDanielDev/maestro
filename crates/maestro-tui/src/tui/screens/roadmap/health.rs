//! Schedule health for a roadmap milestone (#1272).
//! Shown as glyph + word, so the state survives without colour.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::provider::types::Milestone;
use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Late(u32),
    AtRisk,
    OnTrack,
    NoDate,
    Done,
}

impl Health {
    /// Derived only from data GitHub returns. Overdue is late. Due within
    /// 7 days with under 80% closed is at risk. No due date is no date.
    pub fn of(m: &Milestone, today: NaiveDate) -> Self {
        let total = m.open_issues + m.closed_issues;
        let closed_state = m.state.eq_ignore_ascii_case("closed");
        if closed_state || (total > 0 && m.open_issues == 0) {
            return Self::Done;
        }
        let Some(due) = m.due_on.as_deref().and_then(parse_day) else {
            return Self::NoDate;
        };
        let days = (due - today).num_days();
        let closed_share = f64::from(m.closed_issues) / f64::from(total.max(1));
        match days {
            d if d < 0 => Self::Late(u32::try_from(d.unsigned_abs()).unwrap_or(u32::MAX)),
            d if d <= 7 && closed_share < 0.8 => Self::AtRisk,
            _ => Self::OnTrack,
        }
    }

    /// Glyph and word, for example `✗ late 4d`. Colour is added by the caller.
    pub fn label(self) -> String {
        match self {
            Self::Late(days) => format!("✗ late {days}d"),
            Self::AtRisk => "◐ at risk".into(),
            Self::OnTrack => "● on track".into(),
            Self::NoDate => "· no date".into(),
            Self::Done => "✓ done".into(),
        }
    }
}

/// Reads the `YYYY-MM-DD` day from a GitHub timestamp.
fn parse_day(raw: &str) -> Option<NaiveDate> {
    raw.get(..10)
        .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(open: u32, closed: u32, due: Option<&str>) -> Milestone {
        Milestone {
            number: 1,
            title: "v0.1.0".into(),
            description: String::new(),
            state: "open".into(),
            open_issues: open,
            closed_issues: closed,
            due_on: due.map(str::to_string),
            created_at: None,
        }
    }

    fn closed(open: u32, closed: u32, due: Option<&str>) -> Milestone {
        Milestone {
            state: "closed".into(),
            ..ms(open, closed, due)
        }
    }

    #[test]
    fn roadmap_health() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).expect("date");
        let cases = [
            (ms(3, 3, Some("2026-11-25T08:00:00Z")), Health::Late(5)),
            (ms(3, 1, Some("2026-12-03T08:00:00Z")), Health::AtRisk),
            (ms(1, 4, Some("2026-12-03T08:00:00Z")), Health::OnTrack),
            (ms(5, 0, Some("2027-02-01T08:00:00Z")), Health::OnTrack),
            (ms(2, 0, None), Health::NoDate),
            (ms(0, 3, Some("2026-11-01T08:00:00Z")), Health::Done),
            (ms(4, 0, Some("not a date")), Health::NoDate),
            // A closed milestone is done even if issues are still open.
            (closed(2, 1, Some("2026-11-01T08:00:00Z")), Health::Done),
            // Day boundaries: due today is not late; 7 days is at risk; 8 days is on track.
            (ms(3, 1, Some("2026-11-30T08:00:00Z")), Health::AtRisk),
            (ms(3, 1, Some("2026-12-07T08:00:00Z")), Health::AtRisk),
            (ms(3, 1, Some("2026-12-08T08:00:00Z")), Health::OnTrack),
            (ms(3, 1, Some("2026-11-29T08:00:00Z")), Health::Late(1)),
        ];
        for (milestone, expected) in cases {
            assert_eq!(Health::of(&milestone, today), expected, "{milestone:?}");
        }
    }
}
