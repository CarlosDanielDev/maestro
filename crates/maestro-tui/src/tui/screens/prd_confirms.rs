//! The two confirms on the PRD screen (#1270, design §02.5 "Poka-yoke").
//!
//! - `R` (reset) opens a `TypedConfirm`: the word `reset` must be typed.
//!   `.maestro/prd.toml.bak` is written before the file is removed.
//! - `e` (export) writes at once when `PRD.md` is missing or is the file
//!   maestro wrote last. Over any other file it arms: the first `⏎` arms,
//!   a second `⏎` within 3 s writes.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::Instant;

use crate::prd::export::to_markdown;
use crate::prd::model::Prd;
use crate::prd::store::{FilePrdStore, PrdStore};
use crate::tui::activity_log::LogLevel;
use crate::tui::app::App;
use crate::tui::ds::armed::{ArmedEnter, EnterOutcome};
use crate::tui::ds::confirm::{ConfirmOutcome, TypedConfirm};
use crate::tui::screens::prd::{PrdSaveStatus, PrdSyncStatus};
use crate::tui::screens::prd_dispatch::{queue_sync, write_prd_export};
use crate::util::write_contained;
use crossterm::event::{KeyCode, KeyEvent};

/// The word `[R]` asks you to type before the PRD file is removed.
const RESET_WORD: &str = "reset";

/// `R` on the PRD screen: open the typed reset confirm.
pub fn open_reset(app: &mut App) {
    let Some(screen) = app.screen_state.prd_screen.as_mut() else {
        return;
    };
    screen.reset_confirm = Some(TypedConfirm::new(
        "Reset PRD?",
        RESET_WORD,
        "reset",
        vec![
            (
                "lost".into(),
                "hand-written goals, non-goals and stakeholders".into(),
            ),
            ("kept".into(), "a copy in .maestro/prd.toml.bak".into()),
            (
                "kept".into(),
                "GitHub milestones and issues, read again on sync".into(),
            ),
        ],
    ));
}

/// Route a key to an open confirm. Returns `true` when a confirm took it.
pub fn handle_key(app: &mut App, root: &Path, key: KeyEvent) -> bool {
    let Some(screen) = app.screen_state.prd_screen.as_mut() else {
        return false;
    };
    if let Some(confirm) = screen.reset_confirm.as_mut() {
        match confirm.handle_key(key) {
            ConfirmOutcome::Pending => {}
            ConfirmOutcome::Cancelled => screen.reset_confirm = None,
            ConfirmOutcome::Confirmed => {
                screen.reset_confirm = None;
                reset_prd(app, root);
            }
        }
        return true;
    }
    if let Some(armed) = screen.export_confirm.as_mut() {
        if key.code == KeyCode::Enter {
            if matches!(armed.on_enter(Instant::now()), EnterOutcome::Commit) {
                screen.export_confirm = None;
                write_export(app, root);
            }
        } else {
            // Any other key, Esc included, disarms.
            screen.export_confirm = None;
        }
        return true;
    }
    false
}

/// `e` on the PRD screen: write `PRD.md` at `root`, or arm over a file
/// maestro did not write.
pub fn request_export(app: &mut App, root: &Path) {
    let last = app
        .screen_state
        .prd_screen
        .as_ref()
        .and_then(|s| s.last_export_hash);
    if target_is_ours_or_absent(root, last) {
        write_export(app, root);
    } else if let Some(screen) = app.screen_state.prd_screen.as_mut() {
        screen.export_confirm = Some(ArmedEnter::new());
    }
}

/// True when `PRD.md` is absent, or holds exactly what maestro wrote last.
fn target_is_ours_or_absent(root: &Path, last: Option<u64>) -> bool {
    match std::fs::read(root.join("PRD.md")) {
        Ok(bytes) => last == Some(hash_bytes(&bytes)),
        // Absent (or unreadable: the write then reports the real error).
        Err(_) => true,
    }
}

fn write_export(app: &mut App, root: &Path) {
    let Some(prd) = app.prd.as_ref() else {
        return;
    };
    let markdown = to_markdown(prd);
    match write_prd_export(root, prd) {
        Ok(path) => {
            if let Some(s) = app.screen_state.prd_screen.as_mut() {
                s.last_export_hash = Some(hash_bytes(markdown.as_bytes()));
            }
            app.activity_log.push_simple(
                "PRD".into(),
                format!("Exported PRD to {}", path.display()),
                LogLevel::Info,
            );
        }
        Err(e) => app.activity_log.push_simple(
            "PRD".into(),
            format!("Export failed: {e}"),
            LogLevel::Error,
        ),
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Read `prd.toml` for the backup. Refuses a symlinked file, so the copy
/// cannot pull in another file. A symlinked `.maestro` is refused by the
/// contained write of the backup, before the removal runs.
/// `Ok(None)` when there is no file to back up.
fn read_prd_for_backup(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "refusing to reset: prd.toml is a symlink",
        )),
        Ok(_) => std::fs::read_to_string(path).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Copy the PRD file to `.bak`, then remove it and re-sync. A failed backup
/// stops the reset, so the file is never removed without its copy.
fn reset_prd(app: &mut App, root: &Path) {
    let path = FilePrdStore::new(root).prd_path();
    match read_prd_for_backup(&path) {
        Ok(Some(body)) => {
            // The backup goes through the contained writer, so a planted
            // `.maestro/prd.toml.bak` symlink cannot redirect it.
            let bak = Path::new(".maestro").join("prd.toml.bak");
            if let Err(e) = write_contained(root, &bak, &body) {
                app.activity_log.push_simple(
                    "PRD".into(),
                    format!("Reset cancelled: backup failed: {e}"),
                    LogLevel::Error,
                );
                return;
            }
            if let Err(e) = std::fs::remove_file(&path) {
                app.activity_log.push_simple(
                    "PRD".into(),
                    format!("Reset failed: {e}"),
                    LogLevel::Error,
                );
                return;
            }
        }
        Ok(None) => {}
        Err(e) => {
            app.activity_log.push_simple(
                "PRD".into(),
                format!("Reset cancelled: {e}"),
                LogLevel::Error,
            );
            return;
        }
    }
    app.prd = Some(Prd::new());
    if let Some(s) = app.screen_state.prd_screen.as_mut() {
        s.dirty = false;
        s.sync_status = PrdSyncStatus::Idle;
        s.save_status = PrdSaveStatus::default();
    }
    app.activity_log.push_simple(
        "PRD".into(),
        "PRD reset — backup at .maestro/prd.toml.bak, re-syncing from GitHub…".into(),
        LogLevel::Warn,
    );
    queue_sync(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prd::export::to_markdown;
    use crate::prd::model::Prd;
    use crate::prd::store::{FilePrdStore, PrdStore};
    use crate::tui::screens::prd::PrdScreen;
    use crossterm::event::{KeyCode, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn type_text(app: &mut App, root: &Path, text: &str) {
        for c in text.chars() {
            handle_key(app, root, key(KeyCode::Char(c)));
        }
    }

    fn prd_app(name: &str) -> App {
        let mut app = crate::tui::make_test_app(name);
        app.prd = Some(Prd::new());
        app.screen_state.prd_screen = Some(PrdScreen::new());
        app
    }

    fn reset_open(app: &App) -> bool {
        app.screen_state
            .prd_screen
            .as_ref()
            .is_some_and(|s| s.reset_confirm.is_some())
    }

    #[test]
    fn prd_reset_typed_and_backup() {
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        let store = FilePrdStore::new(root);
        std::fs::create_dir_all(store.prd_path().parent().unwrap()).unwrap();
        std::fs::write(store.prd_path(), "original").unwrap();
        let bak = store.prd_path().with_file_name("prd.toml.bak");
        let mut app = prd_app("prd-reset-typed");

        open_reset(&mut app);
        assert!(reset_open(&app), "R must open the typed confirm");

        // ⏎ with nothing typed does nothing.
        handle_key(&mut app, root, key(KeyCode::Enter));
        assert!(reset_open(&app));
        assert!(store.prd_path().exists(), "⏎ alone must not reset");

        // Esc cancels and keeps the file.
        handle_key(&mut app, root, key(KeyCode::Esc));
        assert!(!reset_open(&app));
        assert!(store.prd_path().exists(), "Esc must not reset");

        // Typed word, then ⏎: the file goes, after a .bak copy.
        open_reset(&mut app);
        type_text(&mut app, root, "reset");
        handle_key(&mut app, root, key(KeyCode::Enter));
        assert!(
            !store.prd_path().exists(),
            "typed reset must remove the file"
        );
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "original");
    }

    /// Type `reset` and press ⏎ on a fresh app over `root`.
    fn reset_through_confirm(root: &Path) {
        let mut app = prd_app("prd-reset-symlink");
        open_reset(&mut app);
        type_text(&mut app, root, "reset");
        handle_key(&mut app, root, key(KeyCode::Enter));
    }

    #[cfg(unix)]
    #[test]
    fn prd_reset_refuses_symlinks() {
        use std::os::unix::fs::symlink;
        let outside = tempfile::TempDir::new().unwrap();

        // 1: prd.toml itself is a symlink to a file outside the repo.
        let repo = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(repo.path().join(".maestro")).unwrap();
        let victim = outside.path().join("victim.toml");
        std::fs::write(&victim, "VICTIM").unwrap();
        symlink(&victim, repo.path().join(".maestro/prd.toml")).unwrap();
        reset_through_confirm(repo.path());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM");
        assert!(
            std::fs::symlink_metadata(repo.path().join(".maestro/prd.toml"))
                .unwrap()
                .file_type()
                .is_symlink(),
            "symlinked prd.toml must be left alone"
        );
        assert!(!repo.path().join(".maestro/prd.toml.bak").exists());

        // 2: .maestro is a symlink to a directory outside the repo.
        let repo = tempfile::TempDir::new().unwrap();
        let outside_dir = outside.path().join("maestro-dir");
        std::fs::create_dir_all(&outside_dir).unwrap();
        std::fs::write(outside_dir.join("prd.toml"), "original").unwrap();
        symlink(&outside_dir, repo.path().join(".maestro")).unwrap();
        reset_through_confirm(repo.path());
        assert_eq!(
            std::fs::read_to_string(outside_dir.join("prd.toml")).unwrap(),
            "original",
            "a symlinked .maestro must not be reset"
        );
        assert!(!outside_dir.join("prd.toml.bak").exists());

        // 3: prd.toml.bak is a symlink; the backup must not be written through it.
        let repo = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(repo.path().join(".maestro")).unwrap();
        std::fs::write(repo.path().join(".maestro/prd.toml"), "original").unwrap();
        let bak_victim = outside.path().join("bak-victim.txt");
        std::fs::write(&bak_victim, "BAK-VICTIM").unwrap();
        symlink(&bak_victim, repo.path().join(".maestro/prd.toml.bak")).unwrap();
        reset_through_confirm(repo.path());
        assert_eq!(std::fs::read_to_string(&bak_victim).unwrap(), "BAK-VICTIM");
        assert!(
            repo.path().join(".maestro/prd.toml").exists(),
            "a failed backup must keep prd.toml"
        );
    }

    #[test]
    fn prd_export_armed_when_changed() {
        // A PRD.md maestro did not write: e arms, the second ⏎ writes.
        let dir = tempfile::TempDir::new().unwrap();
        let root = dir.path();
        std::fs::write(root.join("PRD.md"), "hand-written").unwrap();
        let mut app = prd_app("prd-export-changed");

        request_export(&mut app, root);
        assert_eq!(
            std::fs::read_to_string(root.join("PRD.md")).unwrap(),
            "hand-written"
        );

        handle_key(&mut app, root, key(KeyCode::Enter));
        assert_eq!(
            std::fs::read_to_string(root.join("PRD.md")).unwrap(),
            "hand-written"
        );

        handle_key(&mut app, root, key(KeyCode::Enter));
        let want = to_markdown(app.prd.as_ref().unwrap());
        assert_eq!(std::fs::read_to_string(root.join("PRD.md")).unwrap(), want);

        // Absent PRD.md: written at once, nothing to arm.
        let fresh = tempfile::TempDir::new().unwrap();
        request_export(&mut app, fresh.path());
        assert!(fresh.path().join("PRD.md").exists());

        // The file maestro wrote last: written at once, no arm.
        if let Some(prd) = app.prd.as_mut() {
            prd.add_goal("changed after export");
        }
        request_export(&mut app, fresh.path());
        let armed = app
            .screen_state
            .prd_screen
            .as_ref()
            .is_some_and(|s| s.export_confirm.is_some());
        assert!(!armed, "our own last export must not arm");
        let want = to_markdown(app.prd.as_ref().unwrap());
        assert_eq!(
            std::fs::read_to_string(fresh.path().join("PRD.md")).unwrap(),
            want
        );
    }
}
