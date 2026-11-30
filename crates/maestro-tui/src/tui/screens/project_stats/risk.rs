use super::types::MilestoneProgress;
use chrono::{DateTime, Utc};

/// Verdict for one milestone row (design §02.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MilestoneRisk {
    OnTrack,
    AtRisk,
    NoDue,
}

/// Compares the pace still needed (open issues per day until the due date)
/// with the pace so far (closed issues per day since the milestone opened).
/// Without a creation date the pace is unknown, so the row counts as on track.
pub fn risk_of(m: &MilestoneProgress, now: DateTime<Utc>) -> MilestoneRisk {
    let remaining = m.total.saturating_sub(m.closed);
    if remaining == 0 {
        return MilestoneRisk::OnTrack;
    }
    let Some(due) = m.due_on else {
        return MilestoneRisk::NoDue;
    };
    let days_left = (due - now).num_seconds() as f64 / 86_400.0;
    if days_left <= 0.0 {
        return MilestoneRisk::AtRisk;
    }
    let Some(created) = m.created_at else {
        return MilestoneRisk::OnTrack;
    };
    let elapsed = (now - created).num_seconds() as f64 / 86_400.0;
    if elapsed <= 0.0 {
        return MilestoneRisk::OnTrack;
    }
    let pace = m.closed as f64 / elapsed;
    let needed = remaining as f64 / days_left;
    if needed > pace {
        MilestoneRisk::AtRisk
    } else {
        MilestoneRisk::OnTrack
    }
}
