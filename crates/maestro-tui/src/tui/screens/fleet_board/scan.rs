//! Background scan for the Fleet board (#1275). The transcript walk runs on
//! a blocking thread, so the UI thread never waits on a large `~/.claude`.
//! Each folder that is read sends back a full snapshot of the rows, so the
//! board fills in as the walk goes.

use super::rows::{FleetRow, build_rows};
use crate::session::discovery::scan_transcripts_batched;
use crate::session::types::Session;
use crate::tui::app::TuiDataEvent;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc::UnboundedSender;

static NEXT_SCAN_ID: AtomicU64 = AtomicU64::new(1);

/// A new id for one board open. Events carry it, so rows from an earlier
/// open that is still reading never land on the board that replaced it.
pub fn next_scan_id() -> u64 {
    NEXT_SCAN_ID.fetch_add(1, Ordering::Relaxed)
}

/// Walk the transcripts under `home` and send row snapshots to `tx`. The
/// first snapshot holds only the pool rows, which are already in memory.
/// Every later one adds the transcripts of one more folder. `Done` closes
/// the scan. A missing `home` scans nothing.
pub fn run_scan(
    tx: UnboundedSender<TuiDataEvent>,
    scan_id: u64,
    pool: Vec<Session>,
    repo: String,
    home: Option<PathBuf>,
) {
    let pool_refs: Vec<&Session> = pool.iter().collect();
    let mut transcripts = Vec::new();
    send_rows(&tx, scan_id, build_rows(&pool_refs, &repo, &transcripts));
    if let Some(home) = home {
        scan_transcripts_batched(&home, |batch| {
            transcripts.extend(batch);
            send_rows(&tx, scan_id, build_rows(&pool_refs, &repo, &transcripts));
        });
    }
    let _ = tx.send(TuiDataEvent::FleetScanDone { scan_id });
}

fn send_rows(tx: &UnboundedSender<TuiDataEvent>, scan_id: u64, rows: Vec<FleetRow>) {
    let _ = tx.send(TuiDataEvent::FleetScanRows { scan_id, rows });
}
