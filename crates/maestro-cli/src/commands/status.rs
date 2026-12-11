use crate::session::cost_total::{
    cost_is_unknown, total_cost_display, unpriced_count, unpriced_note,
};
use crate::session::types::SessionStatus;
use crate::state::store::StateStore;
use crate::state::types::MaestroState;
use std::collections::BTreeMap;

/// Build the `cargo run -- cost` report text. Pure formatter over
/// `MaestroState` so tests can assert output without touching disk.
/// Adds a `=== Per-provider breakdown ===` section grouped by
/// `Session.agent_id` (falling back to `"unknown"`) to satisfy
/// issue #769 AC #4 — closes the v0.29.5 observability umbrella.
pub fn format_cost_report(state: &MaestroState) -> String {
    let mut out = String::new();
    out.push_str("=== Maestro Spending Report ===\n");
    push_total(&mut out, "Total", state);
    out.push('\n');

    if state.sessions.is_empty() {
        return out;
    }

    let mut by_provider: BTreeMap<String, (f64, u32, usize)> = BTreeMap::new();
    for s in &state.sessions {
        let key = s.agent_id.clone().unwrap_or_else(|| "unknown".to_string());
        let entry = by_provider.entry(key).or_insert((0.0, 0, 0));
        entry.0 += s.cost_usd;
        entry.1 += 1;
        entry.2 += usize::from(cost_is_unknown(s));
    }

    out.push_str("=== Per-provider breakdown ===\n");
    for (provider, (cost, count, unknown)) in &by_provider {
        let session_word = if *count == 1 { "session" } else { "sessions" };
        // #1155: an unpriced model is not free — its cost is unknown.
        let free_marker = if *unknown > 0 {
            " (cost unknown)"
        } else if cost.abs() < f64::EPSILON {
            " (free)"
        } else {
            ""
        };
        out.push_str(&format!(
            "  {:<10} {} ({} {}{})\n",
            provider,
            total_cost_display(*cost, *unknown),
            count,
            session_word,
            free_marker,
        ));
    }
    out.push('\n');

    for session in &state.sessions {
        let label = match session.issue_number {
            Some(n) => format!("#{:<6}", n),
            None => session.id.to_string()[..8].to_string(),
        };
        out.push_str(&format!(
            "  {} {} ({})\n",
            label,
            session.cost_display(),
            session.status.label(),
        ));
    }

    out
}

pub fn cmd_status() -> anyhow::Result<()> {
    let store = StateStore::new(StateStore::default_path());
    let state = store.load()?;

    if state.sessions.is_empty() {
        println!("No sessions recorded.");
        return Ok(());
    }

    print!("{}", format_status_report(&state));
    Ok(())
}

/// Build the `maestro status` report text. Pure formatter over
/// `MaestroState` so tests can assert output without touching disk.
/// Sessions whose owning maestro process is gone (#1149) are shown as
/// STALE and excluded from the active count, with a pointer to
/// `maestro clean --stale`; staleness is derived from
/// `Session::owner_pid`, never stored.
pub fn format_status_report(state: &MaestroState) -> String {
    let mut out = String::new();
    let stale_count = state.sessions.iter().filter(|s| s.is_stale()).count();
    let active = state
        .sessions
        .iter()
        .filter(|s| !s.status.is_terminal() && !s.is_stale())
        .count();
    out.push_str(&format!(
        "Sessions: {} total, {} active\n",
        state.sessions.len(),
        active
    ));
    push_total(&mut out, "Total cost", state);
    out.push('\n');

    for session in &state.sessions {
        let label = match session.issue_number {
            Some(n) => format!("#{}", n),
            None => session.id.to_string()[..8].to_string(),
        };
        let (symbol, status_label) = if session.is_stale() {
            // Derived staleness (#1149): there is no SessionStatus variant
            // for it, so the alert glyph doubles as the stale marker.
            (SessionStatus::Stalled.symbol(), "STALE")
        } else {
            (session.status.symbol(), session.status.label())
        };
        out.push_str(&format!(
            "  {} {} {} {} {}\n",
            symbol,
            label,
            status_label,
            session.cost_display(),
            session.elapsed_display(),
        ));
    }

    if stale_count > 0 {
        out.push_str(&format!(
            "\n{stale_count} stale session(s) — run `maestro clean --stale` to remove their worktrees (preview with --dry-run).\n"
        ));
    }

    out
}

/// `<label>: $1.23` (or `$?` / `$1.23 + $?`, #1755), then the unpriced
/// note when some session's cost is unknown.
fn push_total(out: &mut String, label: &str, state: &MaestroState) {
    let unpriced = unpriced_count(&state.sessions);
    let total = total_cost_display(state.total_cost_usd, unpriced);
    out.push_str(&format!("{label}: {total}\n"));
    if let Some(note) = unpriced_note(unpriced) {
        out.push_str(&format!("{note}\n"));
    }
}

pub fn cmd_cost() -> anyhow::Result<()> {
    let store = StateStore::new(StateStore::default_path());
    let state = store.load()?;
    print!("{}", format_cost_report(&state));
    Ok(())
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
