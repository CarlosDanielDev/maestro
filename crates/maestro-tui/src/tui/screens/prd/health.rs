//! Section health for the PRD doc strip and section list (#1270, design §02.5).
//!
//! The glyph is the health: `✓` complete, `!` thin, `○` empty. The thresholds
//! are kept low on purpose. They flag what is missing; they are not a writing
//! score.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::prd::model::Prd;
use crate::tui::screens::prd::state::PrdSection;
use chrono::{DateTime, Duration, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionHealth {
    Complete,
    Thin,
    Empty,
}

impl PrdSection {
    /// Health of this section for `prd`, judged at `now`.
    pub fn health(self, prd: &Prd, now: DateTime<Utc>) -> SectionHealth {
        use SectionHealth::*;
        match self {
            Self::Vision => match prd.vision.trim().chars().count() {
                0 => Empty,
                1..=79 => Thin,
                _ => Complete,
            },
            Self::Goals => match prd.goals.len() {
                0 => Empty,
                1 | 2 => Thin,
                _ => Complete,
            },
            Self::NonGoals => {
                if prd.non_goals.is_empty() {
                    Empty
                } else {
                    Complete
                }
            }
            Self::Stakeholders => {
                if prd.stakeholders.is_empty() {
                    Empty
                } else {
                    Complete
                }
            }
            Self::CurrentState => match prd.synced_at {
                None => Empty,
                Some(t) if now - t > Duration::hours(24) => Thin,
                Some(_) => Complete,
            },
            Self::Timeline => match prd.timeline.as_slice() {
                [] => Empty,
                tl if tl.iter().all(|m| m.target_date.is_none()) => Thin,
                _ => Complete,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prd::model::{Stakeholder, TimelineMilestone};
    use chrono::NaiveDate;

    fn at(hours_ago: i64, now: DateTime<Utc>) -> DateTime<Utc> {
        now - Duration::hours(hours_ago)
    }

    /// One row per §02.5 rule. Each row names the section, the state of the
    /// PRD, and the health it must show.
    #[test]
    fn prd_section_health() {
        let now = Utc::now();
        let mut synced = Prd::new();
        synced.synced_at = Some(at(1, now));
        let mut stale = Prd::new();
        stale.synced_at = Some(at(25, now));
        let mut dated = Prd::new();
        let mut m = TimelineMilestone::new("v1");
        m.target_date = NaiveDate::from_ymd_opt(2027, 1, 1);
        dated.timeline.push(m);
        let mut undated = Prd::new();
        undated.timeline.push(TimelineMilestone::new("v1"));
        let goals = |n: usize| {
            let mut p = Prd::new();
            for i in 0..n {
                p.add_goal(format!("goal {i}"));
            }
            p
        };
        let vision = |text: String| {
            let mut p = Prd::new();
            p.vision = text;
            p
        };
        let mut stakeholders = Prd::new();
        stakeholders.stakeholders.push(Stakeholder {
            name: "Ana".into(),
            role: "PM".into(),
        });
        let mut non_goals = Prd::new();
        non_goals.non_goals.push("no sync push".into());

        let cases: Vec<(PrdSection, Prd, SectionHealth)> = vec![
            (PrdSection::Vision, Prd::new(), SectionHealth::Empty),
            (
                PrdSection::Vision,
                vision("   ".into()),
                SectionHealth::Empty,
            ),
            (
                PrdSection::Vision,
                vision("x".repeat(79)),
                SectionHealth::Thin,
            ),
            (
                PrdSection::Vision,
                vision("x".repeat(80)),
                SectionHealth::Complete,
            ),
            (PrdSection::Goals, goals(0), SectionHealth::Empty),
            (PrdSection::Goals, goals(1), SectionHealth::Thin),
            (PrdSection::Goals, goals(2), SectionHealth::Thin),
            (PrdSection::Goals, goals(3), SectionHealth::Complete),
            (PrdSection::NonGoals, Prd::new(), SectionHealth::Empty),
            (PrdSection::NonGoals, non_goals, SectionHealth::Complete),
            (PrdSection::Stakeholders, Prd::new(), SectionHealth::Empty),
            (
                PrdSection::Stakeholders,
                stakeholders,
                SectionHealth::Complete,
            ),
            (PrdSection::CurrentState, Prd::new(), SectionHealth::Empty),
            (PrdSection::CurrentState, stale, SectionHealth::Thin),
            (PrdSection::CurrentState, synced, SectionHealth::Complete),
            (PrdSection::Timeline, Prd::new(), SectionHealth::Empty),
            (PrdSection::Timeline, undated, SectionHealth::Thin),
            (PrdSection::Timeline, dated, SectionHealth::Complete),
        ];

        for (section, prd, want) in cases {
            assert_eq!(section.health(&prd, now), want, "{section:?}");
        }
    }
}
