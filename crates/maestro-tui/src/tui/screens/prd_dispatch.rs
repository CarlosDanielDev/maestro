//! Dispatch shim for the PRD screen (#321).
//!
//! The PRD screen needs simultaneous mutable access to the screen state
//! (cursor/edit buffer) and the App-owned `Prd` document. Bridging that
//! through the `Screen` trait would require restructuring; instead this
//! module wires the screen directly into App state and translates the
//! returned `PrdAction` into the existing `ScreenAction` vocabulary.

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::prd::export::to_markdown;
use crate::prd::model::Prd;
use crate::prd::store::{FilePrdStore, PrdStore};
use crate::tui::activity_log::LogLevel;
use crate::tui::app::App;
use crate::tui::screens::ScreenAction;
use crate::tui::screens::prd::{PrdAction, PrdScreen, PrdSyncStatus};
use crossterm::event::Event;
use std::time::Instant;

pub fn dispatch_input(app: &mut App, event: &Event) -> ScreenAction {
    let key = match event {
        Event::Key(key) => key,
        Event::Paste(_) => return paste_into_edit(app, event),
        _ => return ScreenAction::None,
    };

    // Lazily seed in-memory PRD if missing — load from disk if present.
    ensure_loaded(app);

    // Explore panel intercepts keys when open.
    if app.prd_show_explore {
        return handle_explore_key(app, key.code);
    }

    // Poka-yoke (#1270): an open reset or export confirm takes the key first.
    if super::prd_confirms::handle_key(app, &repo_root(), *key) {
        return ScreenAction::None;
    }

    // Top-level keys that aren't part of the focused-section editor. An
    // open edit buffer takes them as text (#972).
    let editing = (app.screen_state.prd_screen.as_ref()).is_some_and(|s| s.edit.is_some());
    match key.code {
        _ if editing => {}
        crossterm::event::KeyCode::Char('o') => {
            app.prd_show_explore = true;
            app.prd_explore_cursor = 0;
            return ScreenAction::None;
        }
        crossterm::event::KeyCode::Char('R') => {
            super::prd_confirms::open_reset(app);
            return ScreenAction::None;
        }
        _ => {}
    }

    let Some(prd) = app.prd.as_mut() else {
        return ScreenAction::None;
    };
    let Some(screen) = app.screen_state.prd_screen.as_mut() else {
        return ScreenAction::None;
    };

    let action = crate::tui::screens::prd::input::handle_key(screen, prd, *key);
    drop_guard(action, app)
}

/// Bracketed paste goes to the open edit buffer only (#972).
fn paste_into_edit(app: &mut App, event: &Event) -> ScreenAction {
    let (Some(prd), Some(screen)) = (app.prd.as_mut(), app.screen_state.prd_screen.as_mut()) else {
        return ScreenAction::None;
    };
    let action = crate::tui::screens::prd::input::handle_event(screen, prd, event.clone());
    drop_guard(action, app)
}

fn handle_explore_key(app: &mut App, code: crossterm::event::KeyCode) -> ScreenAction {
    use crossterm::event::KeyCode;
    match code {
        KeyCode::Esc | KeyCode::Char('o') | KeyCode::Char('q') => {
            app.prd_show_explore = false;
        }
        KeyCode::Down | KeyCode::Char('j')
            if app.prd_explore_cursor + 1 < app.prd_candidates.len() =>
        {
            app.prd_explore_cursor += 1;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.prd_explore_cursor = app.prd_explore_cursor.saturating_sub(1);
        }
        KeyCode::Enter => {
            ingest_chosen_candidate(app);
            app.prd_show_explore = false;
        }
        _ => {}
    }
    ScreenAction::None
}

fn ingest_chosen_candidate(app: &mut App) {
    let Some(candidate) = app.prd_candidates.get(app.prd_explore_cursor).cloned() else {
        return;
    };
    let parsed = crate::prd::ingest::parse_markdown(&candidate.body);
    if parsed.is_empty() {
        app.activity_log.push_simple(
            "PRD".into(),
            format!(
                "Selected source [{}] had no parseable PRD content",
                candidate.source.label()
            ),
            LogLevel::Warn,
        );
        return;
    }
    let Some(prd) = app.prd.as_mut() else {
        return;
    };
    let report = prd.merge_ingested(&parsed);
    if let Some(s) = app.screen_state.prd_screen.as_mut() {
        s.dirty = true;
    }
    let identifier = if candidate.number > 0 {
        format!("#{}", candidate.number)
    } else {
        candidate.title.clone()
    };
    let summary = crate::tui::app::data_handler::format_merge_summary(
        &report,
        &identifier,
        candidate.source.label(),
    )
    .unwrap_or_else(|| {
        format!(
            "no new content from [{}] {identifier}",
            candidate.source.label()
        )
    });
    app.activity_log
        .push_simple("PRD".into(), summary, LogLevel::Info);
    save_prd(app);
}

/// Translate `PrdAction` → `ScreenAction` while performing side effects on
/// App state (save/sync/export). Pulled out so the dispatcher above stays
/// focused on borrow scoping.
fn drop_guard(action: PrdAction, app: &mut App) -> ScreenAction {
    match action {
        PrdAction::None => ScreenAction::None,
        PrdAction::Back => ScreenAction::Pop,
        PrdAction::Save => {
            save_prd(app);
            ScreenAction::None
        }
        PrdAction::Export => {
            super::prd_confirms::request_export(app, &repo_root());
            ScreenAction::None
        }
        PrdAction::Sync => {
            queue_sync(app);
            ScreenAction::None
        }
    }
}

pub fn ensure_loaded(app: &mut App) {
    if app.prd.is_some() && app.screen_state.prd_screen.is_some() {
        return;
    }
    let store = FilePrdStore::new(repo_root());
    let (prd, was_seeded) = match store.load() {
        Ok(Some(p)) => (p, false),
        Ok(None) => (Prd::new(), true),
        Err(e) => {
            app.activity_log.push_simple(
                "PRD".into(),
                format!("Failed to load PRD: {e}"),
                LogLevel::Warn,
            );
            (Prd::new(), true)
        }
    };
    app.prd.get_or_insert(prd);
    app.screen_state
        .prd_screen
        .get_or_insert_with(PrdScreen::new);
    // First-load on a fresh PRD: auto-sync from GitHub so Current State +
    // Timeline are populated immediately rather than blank. The user can
    // still press [y] to refresh later.
    if was_seeded {
        app.activity_log.push_simple(
            "PRD".into(),
            "First PRD load — fetching milestones + issues from GitHub…".into(),
            LogLevel::Info,
        );
        app.pending_commands
            .push(crate::tui::app::TuiCommand::SyncPrd);
    }
}

fn save_prd(app: &mut App) {
    let Some(prd) = app.prd.as_ref() else {
        return;
    };
    let store = FilePrdStore::new(repo_root());
    match store.save(prd) {
        Ok(()) => {
            if let Some(s) = app.screen_state.prd_screen.as_mut() {
                s.dirty = false;
                s.save_status.last_saved = Some(Instant::now());
                s.save_status.last_error = None;
            }
            app.activity_log.push_simple(
                "PRD".into(),
                format!("PRD saved to {}", store.prd_path().display()),
                LogLevel::Info,
            );
        }
        Err(e) => {
            if let Some(s) = app.screen_state.prd_screen.as_mut() {
                s.save_status.last_error = Some(e.to_string());
            }
            app.activity_log.push_simple(
                "PRD".into(),
                format!("PRD save failed: {e}"),
                LogLevel::Error,
            );
        }
    }
}

/// Write `PRD.md` at `root`, refusing a repo-planted symlink there (#1313).
pub(super) fn write_prd_export(
    root: &std::path::Path,
    prd: &Prd,
) -> std::io::Result<std::path::PathBuf> {
    let rel = std::path::Path::new("PRD.md");
    crate::util::write_contained(root, rel, &to_markdown(prd))?;
    Ok(root.join(rel))
}

pub(super) fn queue_sync(app: &mut App) {
    // Mark the screen state so the header chip flips to "⟳ Syncing…" on
    // the next render — without this the user has no immediate feedback
    // that their keypress did anything.
    if let Some(s) = app.screen_state.prd_screen.as_mut() {
        s.sync_status = PrdSyncStatus::Syncing {
            started_at: Instant::now(),
        };
    }
    app.activity_log.push_simple(
        "PRD".into(),
        "Fetching milestones + issues from GitHub…".into(),
        LogLevel::Info,
    );
    app.pending_commands
        .push(crate::tui::app::TuiCommand::SyncPrd);
}

fn repo_root() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn r_opens_typed_reset_confirm_only() {
        // Poka-yoke (#1270): R opens the typed confirm; it never resets by itself.
        let mut app = crate::tui::make_test_app("prd-reset-open");
        app.prd = Some(Prd::new());
        app.screen_state.prd_screen = Some(crate::tui::screens::prd::PrdScreen::new());
        let action = dispatch_input(&mut app, &key(KeyCode::Char('R')));
        assert_eq!(action, ScreenAction::None);
        let open = app
            .screen_state
            .prd_screen
            .as_ref()
            .is_some_and(|s| s.reset_confirm.is_some());
        assert!(open, "R must open the typed reset confirm");
    }

    /// App with the PRD screen open on Goals and `n` pressed (edit open).
    fn app_editing_new_goal(name: &str) -> App {
        use crate::tui::screens::prd::PrdSection;
        let mut app = crate::tui::make_test_app(name);
        app.tui_mode = crate::tui::app::TuiMode::Prd;
        app.prd = Some(Prd::new());
        let mut screen = PrdScreen::new();
        screen.focus = PrdSection::Goals;
        app.screen_state.prd_screen = Some(screen);
        dispatch_input(&mut app, &key(KeyCode::Char('n')));
        app
    }

    fn edit_text(app: &App) -> String {
        use crate::tui::screens::prd::EditTarget;
        match app
            .screen_state
            .prd_screen
            .as_ref()
            .and_then(|s| s.edit.as_ref())
        {
            Some(EditTarget::NewGoal { buffer }) => buffer.text(),
            other => panic!("expected a NewGoal edit, got {}", other.is_some()),
        }
    }

    #[test]
    fn paste_reaches_edit_buffer_through_app() {
        // #972: the run loop sends bracketed paste to `App::handle_paste`.
        let mut app = app_editing_new_goal("prd-paste-972");
        dispatch_input(&mut app, &key(KeyCode::Char('a')));
        dispatch_input(&mut app, &key(KeyCode::Char('c')));
        dispatch_input(&mut app, &key(KeyCode::Left));
        app.handle_paste("bb");
        assert_eq!(edit_text(&app), "abbc");
    }

    #[test]
    fn o_and_r_type_into_edit_buffer() {
        // #972: screen keys `o` (explore) and `R` (reset) must not fire
        // while the goal field takes text.
        let mut app = app_editing_new_goal("prd-type-or-972");
        for c in "oR".chars() {
            dispatch_input(&mut app, &key(KeyCode::Char(c)));
        }
        assert_eq!(edit_text(&app), "oR");
        assert!(!app.prd_show_explore, "o must not open the explore panel");
    }

    // ── Export symlink hardening (#1313) ──────────────────────────────

    #[test]
    fn export_writes_prd_md_at_root() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(dir.path().join("PRD.md"), "old").unwrap();

        let path = write_prd_export(dir.path(), &Prd::new()).unwrap();

        assert_eq!(path, dir.path().join("PRD.md"));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            to_markdown(&Prd::new())
        );
    }

    #[test]
    fn export_refuses_symlinked_prd_md_leaving_victim_untouched() {
        let dir = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let victim = outside.path().join("victim.md");
        std::fs::write(&victim, "ORIGINAL").unwrap();
        std::os::unix::fs::symlink(&victim, dir.path().join("PRD.md")).unwrap();

        let err = write_prd_export(dir.path(), &Prd::new()).unwrap_err();

        assert!(err.to_string().contains("symlink"), "got: {err}");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "ORIGINAL");
    }

    #[test]
    fn export_refuses_dangling_symlinked_prd_md() {
        let dir = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let victim = outside.path().join("victim.md");
        std::os::unix::fs::symlink(&victim, dir.path().join("PRD.md")).unwrap();

        write_prd_export(dir.path(), &Prd::new()).unwrap_err();

        assert!(!victim.exists(), "dangling link must not create the target");
    }
}
