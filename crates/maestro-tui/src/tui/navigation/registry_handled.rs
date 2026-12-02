//! #1615: `/` filter and ⌃S commit act only on the screens that handle
//! them, so they are declared per screen, not Global. Hidden: those
//! screens draw their own footers, and a registry footer would replace
//! them. Help still lists hidden keys.

use crossterm::event::KeyCode;

use super::{Action as A, Binding, Chord, Danger, Scope};
use crate::tui::app::TuiMode;

pub(super) fn blocks() -> Vec<Binding> {
    let ch = |c| Chord::key(KeyCode::Char(c));
    let s = |scope, chord, action, label| {
        Binding::new(chord, scope, action, Danger::Safe, label).hidden()
    };
    let roadmap = Scope::Screen(TuiMode::Roadmap);
    let queue = Scope::Screen(TuiMode::QueueConfirmation);
    let issues = Scope::Screen(TuiMode::IssueBrowser);
    let settings = Scope::Screen(TuiMode::Settings);
    vec![
        s(roadmap, ch('/'), A::Filter, "filter"),
        s(queue, Chord::ctrl('s'), A::Commit, "commit"),
        s(issues, ch('/'), A::Filter, "filter"),
        s(issues, Chord::ctrl('s'), A::Commit, "commit"),
        s(settings, ch('/'), A::Filter, "filter"),
        s(settings, Chord::ctrl('s'), A::Commit, "commit"),
    ]
}
