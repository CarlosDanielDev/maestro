//! PRD screen input handler (#321).

#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use crate::prd::model::Prd;
use crate::tui::screens::prd::state::{EditTarget, PrdAction, PrdPane, PrdScreen, PrdSection};
use crate::tui::widgets::input::{Input, InputConfig};
use crossterm::event::{Event, KeyCode, KeyEvent};

pub fn handle_key(screen: &mut PrdScreen, prd: &mut Prd, key: KeyEvent) -> PrdAction {
    // First user interaction dismisses the welcome banner so it stops
    // taking screen real-estate after they've gotten oriented.
    screen.first_view = false;
    if screen.edit.is_some() {
        return handle_edit_event(screen, prd, Event::Key(key));
    }
    handle_view_key(key, screen, prd)
}

/// Route a raw event from the PRD dispatch (#972): keys go through
/// [`handle_key`]; a bracketed paste goes to the open edit buffer and is
/// ignored when no buffer is open.
pub fn handle_event(screen: &mut PrdScreen, prd: &mut Prd, event: Event) -> PrdAction {
    match event {
        Event::Key(key) => handle_key(screen, prd, key),
        Event::Paste(_) if screen.edit.is_some() => {
            screen.first_view = false;
            handle_edit_event(screen, prd, event)
        }
        _ => PrdAction::None,
    }
}

fn handle_edit_event(screen: &mut PrdScreen, prd: &mut Prd, event: Event) -> PrdAction {
    // Enter and Esc are commit/cancel — do not forward to the editor.
    if let Event::Key(key) = &event {
        match key.code {
            KeyCode::Esc => {
                screen.edit = None;
                return PrdAction::None;
            }
            KeyCode::Enter => {
                let mode = match &screen.edit {
                    Some(EditTarget::NewGoal { .. }) => EditMode::NewGoal,
                    Some(EditTarget::NewNonGoal { .. }) => EditMode::NewNonGoal,
                    None => return PrdAction::None,
                };
                let committed = match mode {
                    EditMode::NewGoal => screen.commit_new_goal(prd),
                    EditMode::NewNonGoal => screen.commit_new_non_goal(prd),
                };
                return if committed {
                    PrdAction::Save
                } else {
                    PrdAction::None
                };
            }
            _ => {}
        }
    }
    // Forward everything else (chars, arrows, backspace, paste) to Input.
    if let Some(target) = screen.edit.as_mut() {
        let buf = match target {
            EditTarget::NewGoal { buffer } => buffer,
            EditTarget::NewNonGoal { buffer } => buffer,
        };
        buf.input(event);
    }
    PrdAction::None
}

#[derive(Copy, Clone)]
enum EditMode {
    NewGoal,
    NewNonGoal,
}

fn handle_view_key(key: KeyEvent, screen: &mut PrdScreen, prd: &mut Prd) -> PrdAction {
    // Poka-yoke (#1022): any key other than `d` disarms a pending goal delete.
    if !matches!(key.code, KeyCode::Char('d')) {
        screen.pending_delete = false;
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => PrdAction::Back,
        KeyCode::Tab | KeyCode::BackTab => {
            screen.toggle_pane();
            PrdAction::None
        }
        KeyCode::Right | KeyCode::Char('l') => {
            screen.focus_content_pane();
            PrdAction::None
        }
        KeyCode::Left | KeyCode::Char('h') => {
            screen.focus_sections_pane();
            PrdAction::None
        }
        KeyCode::Down | KeyCode::Char('j') => {
            match screen.pane {
                PrdPane::Sections => screen.focus_next(),
                PrdPane::Content => screen.cursor_down_in_focus(prd),
            }
            PrdAction::None
        }
        KeyCode::Up | KeyCode::Char('k') => {
            match screen.pane {
                PrdPane::Sections => screen.focus_prev(),
                PrdPane::Content => screen.cursor_up_in_focus(),
            }
            PrdAction::None
        }
        KeyCode::Char('s') => PrdAction::Save,
        KeyCode::Char('e') => PrdAction::Export,
        KeyCode::Char('y') => PrdAction::Sync,
        KeyCode::Char('n') => {
            screen.edit = Some(match screen.focus {
                PrdSection::Goals => EditTarget::NewGoal {
                    buffer: Input::single_line(InputConfig::new()),
                },
                PrdSection::NonGoals => EditTarget::NewNonGoal {
                    buffer: Input::single_line(InputConfig::new()),
                },
                _ => return PrdAction::None,
            });
            PrdAction::None
        }
        KeyCode::Char(' ') if matches!(screen.focus, PrdSection::Goals) => {
            if screen.toggle_goal_done(prd) {
                PrdAction::Save
            } else {
                PrdAction::None
            }
        }
        KeyCode::Char('d') => {
            if screen.pending_delete {
                // Second `d` — confirm the delete.
                screen.pending_delete = false;
                let removed = match screen.focus {
                    PrdSection::Goals => screen.delete_focused_goal(prd),
                    PrdSection::NonGoals => screen.delete_focused_non_goal(prd),
                    _ => false,
                };
                if removed {
                    PrdAction::Save
                } else {
                    PrdAction::None
                }
            } else if matches!(screen.focus, PrdSection::Goals | PrdSection::NonGoals) {
                // First `d` only arms — the delete needs a second press.
                screen.pending_delete = true;
                PrdAction::None
            } else {
                PrdAction::None
            }
        }
        _ => PrdAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn esc_in_view_mode_returns_back() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        assert_eq!(
            handle_key(&mut s, &mut p, key(KeyCode::Esc)),
            PrdAction::Back
        );
    }

    #[test]
    fn s_returns_save() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        assert_eq!(
            handle_key(&mut s, &mut p, key(KeyCode::Char('s'))),
            PrdAction::Save
        );
    }

    #[test]
    fn e_returns_export() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        assert_eq!(
            handle_key(&mut s, &mut p, key(KeyCode::Char('e'))),
            PrdAction::Export
        );
    }

    // ── Poka-yoke (#1022): goal delete needs a second `d` ────────────────

    #[test]
    fn first_d_arms_delete_without_removing() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        s.focus = PrdSection::Goals;
        p.add_goal("keep me");
        let action = handle_key(&mut s, &mut p, key(KeyCode::Char('d')));
        assert_eq!(action, PrdAction::None);
        assert!(s.pending_delete, "first d must arm the confirm");
        assert_eq!(p.goals.len(), 1, "first d must NOT delete");
    }

    #[test]
    fn second_d_confirms_delete() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        s.focus = PrdSection::Goals;
        p.add_goal("bye");
        handle_key(&mut s, &mut p, key(KeyCode::Char('d')));
        let action = handle_key(&mut s, &mut p, key(KeyCode::Char('d')));
        assert_eq!(action, PrdAction::Save);
        assert_eq!(p.goals.len(), 0, "second d deletes");
        assert!(!s.pending_delete);
    }

    #[test]
    fn other_key_disarms_delete() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        s.focus = PrdSection::Goals;
        p.add_goal("keep");
        handle_key(&mut s, &mut p, key(KeyCode::Char('d')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('j'))); // any other key
        assert!(!s.pending_delete, "a non-d key cancels the armed delete");
        assert_eq!(p.goals.len(), 1);
    }

    #[test]
    fn tab_switches_to_content_pane_and_returns_none() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        let action = handle_key(&mut s, &mut p, key(KeyCode::Tab));
        assert_eq!(action, PrdAction::None);
        assert_eq!(s.pane, PrdPane::Content);
        assert_eq!(s.focus, PrdSection::Vision);
    }

    #[test]
    fn down_in_sections_pane_advances_focus() {
        let mut s = PrdScreen::new();
        let mut p = Prd::new();
        let action = handle_key(&mut s, &mut p, key(KeyCode::Down));
        assert_eq!(action, PrdAction::None);
        assert_eq!(s.focus, PrdSection::Goals);
    }

    #[test]
    fn j_in_content_pane_moves_goal_cursor() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        s.pane = PrdPane::Content;
        let mut p = Prd::new();
        p.add_goal("a");
        p.add_goal("b");
        let action = handle_key(&mut s, &mut p, key(KeyCode::Char('j')));
        assert_eq!(action, PrdAction::None);
        assert_eq!(s.goal_cursor, 1);
    }

    #[test]
    fn n_in_goals_opens_edit_buffer_for_new_goal() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
        assert!(matches!(s.edit, Some(EditTarget::NewGoal { .. })));
    }

    #[test]
    fn typing_in_edit_mode_appends_to_buffer() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('h')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('i')));
        if let Some(EditTarget::NewGoal { buffer }) = &s.edit {
            assert_eq!(buffer.text(), "hi");
        } else {
            panic!("expected NewGoal edit target");
        }
    }

    #[test]
    fn enter_in_edit_mode_commits_and_saves() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
        for c in "ship".chars() {
            handle_key(&mut s, &mut p, key(KeyCode::Char(c)));
        }
        let action = handle_key(&mut s, &mut p, key(KeyCode::Enter));
        assert_eq!(action, PrdAction::Save);
        assert_eq!(p.goals.len(), 1);
        assert_eq!(p.goals[0].text, "ship");
        assert!(s.edit.is_none());
    }

    #[test]
    fn esc_in_edit_mode_cancels_without_save() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('x')));
        let action = handle_key(&mut s, &mut p, key(KeyCode::Esc));
        assert_eq!(action, PrdAction::None);
        assert!(s.edit.is_none());
        assert!(p.goals.is_empty());
    }

    #[test]
    fn backspace_in_edit_mode_pops_buffer() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        handle_key(&mut s, &mut p, key(KeyCode::Char('n')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('a')));
        handle_key(&mut s, &mut p, key(KeyCode::Char('b')));
        handle_key(&mut s, &mut p, key(KeyCode::Backspace));
        if let Some(EditTarget::NewGoal { buffer }) = &s.edit {
            assert_eq!(buffer.text(), "a");
        } else {
            panic!("expected edit target");
        }
    }

    #[test]
    fn space_in_goals_toggles_done() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        p.add_goal("first");
        let action = handle_key(&mut s, &mut p, key(KeyCode::Char(' ')));
        assert_eq!(action, PrdAction::Save);
        assert!(p.goals[0].done);
    }

    #[test]
    fn d_in_goals_deletes_focused() {
        let mut s = PrdScreen::new();
        s.focus = PrdSection::Goals;
        let mut p = Prd::new();
        p.add_goal("a");
        p.add_goal("b");
        handle_key(&mut s, &mut p, key(KeyCode::Char('d'))); // arm (poka-yoke #1022)
        let action = handle_key(&mut s, &mut p, key(KeyCode::Char('d')));
        assert_eq!(action, PrdAction::Save);
        assert_eq!(p.goals.len(), 1);
        assert_eq!(p.goals[0].text, "b");
    }
}
