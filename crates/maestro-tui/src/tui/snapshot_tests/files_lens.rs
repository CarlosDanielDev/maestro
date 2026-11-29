//! #1292: the Files lens of Dashboard Deps (§02.20 of
//! `docs/design-system/index.html`) through `navigate_to(AgentGraph)`
//! and `ui::draw`: agents left, edges, files right, the contested file
//! first, at 160 (Wide) and 100 (Regular) columns.

use insta::assert_snapshot;
use ratatui::{Terminal, backend::TestBackend};

use super::promote;
use super::usage::{empty_app, session, tokens};
use crate::session::role::Role;
use crate::session::types::SessionStatus;
use crate::tui::agent_graph::personalities::{glyph_for_role, role_abbrev};
use crate::tui::app::App;
use crate::tui::ui;

const GRAPH_ON: &str = "[project]\nrepo = \"owner/repo\"\n[sessions]\n[budget]\n\
    per_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
    [github]\n[notifications]\n[views]\nagent_graph_enabled = true\n";

/// Three agents: #407 and #409 both edit `src/auth/middleware.rs` (a
/// recorded conflict, #407 holds the claim), #412 edits alone, and
/// `README.md` is only read.
fn lens_app() -> App {
    let mut app = empty_app();
    app.config = Some(toml::from_str(GRAPH_ON).expect("test config"));
    let mut ids = Vec::new();
    for (issue, status, title) in [
        (407, SessionStatus::Running, "auth-refactor"),
        (409, SessionStatus::Running, "session-expiry"),
        (412, SessionStatus::FailedGates, "fleet-sort"),
    ] {
        let mut s = session(issue, status, "claude-opus-4-5", 0.5, tokens(1, 1, 1, 1));
        s.issue_title = Some(title.into());
        s.files_touched = vec!["README.md".into()];
        ids.push(s.id);
        app.pool.enqueue(s);
    }
    promote(&mut app);
    let claims = &mut app.pool.file_claims;
    for (path, who) in [
        ("src/auth/middleware.rs", ids[0]),
        ("src/auth/token.rs", ids[0]),
        ("src/session/expiry.rs", ids[1]),
        ("src/fleet/sort.rs", ids[2]),
        (
            "crates/maestro-tui/src/tui/screens/fleet_board/draw.rs",
            ids[2],
        ),
    ] {
        let _ = claims.claim(path, who);
    }
    claims.record_conflict("src/auth/middleware.rs", ids[0], ids[1]);
    crate::tui::screens::dashboard::usage::open_agent_graph(&mut app);
    app
}

fn draw(app: &mut App, w: u16, h: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| ui::draw(f, app)).unwrap();
    format!("{}", terminal.backend())
}

#[test]
fn files_lens_wide() {
    let mut app = lens_app();
    let out = draw(&mut app, 160, 40);
    let contested = out.find("CONTESTED").expect("contested section");
    assert!(contested < out.find("EDITED").expect("edited section"));
    assert!(out.contains("+ 1 read only"));
    assert_snapshot!(out);
}

#[test]
fn files_lens_regular() {
    let mut app = lens_app();
    let out = draw(&mut app, 100, 30);
    assert!(out.contains("src/auth/middleware.rs"));
    assert_snapshot!(out);
}

/// Compact (80x24, the smallest size past the SizeGuard): no canvas; the
/// agents, then the files with their editors on each row.
#[test]
fn files_lens_compact() {
    let mut app = lens_app();
    let out = draw(&mut app, 80, 24);
    assert!(out.contains("CONTESTED"), "contested section:\n{out}");
    assert!(
        out.contains("#407 #409"),
        "editors on the contested row:\n{out}"
    );
    assert_snapshot!(out);
}

/// #1447: one snapshot per role sprite, as the Wide detail card draws the
/// selected agent (§02.20: the sprite is a nerd-font line block, Wide
/// only, coloured by status). The fixture varies only the role of #407,
/// the agent the lens opens on; everything else is `lens_app`.
fn sprite_app(role: Role) -> App {
    assert!(
        crate::tui::icons::use_nerd_font(),
        "the sprite draws only on a nerd-font terminal"
    );
    let mut app = lens_app();
    app.pool
        .find_by_issue_mut(407)
        .expect("fixture agent #407")
        .session
        .role = role;
    app
}

/// Tripwires before the snapshot: the right agent is selected, the card
/// names the role, and the sprite's first row really drew.
fn assert_sprite_drew(out: &str, role: Role) {
    assert!(out.contains("auth-refactor"), "selected agent #407:\n{out}");
    assert!(
        out.contains(role_abbrev(role)),
        "the card names the role {role:?}:\n{out}"
    );
    let head: String = glyph_for_role(role).rows()[0].iter().collect();
    assert!(
        out.contains(&format!(" {head}")),
        "sprite of {role:?}:\n{out}"
    );
}

#[test]
fn files_lens_card_sprite_implementer() {
    let mut app = sprite_app(Role::Implementer);
    let out = draw(&mut app, 160, 40);
    assert_sprite_drew(&out, Role::Implementer);
    assert_snapshot!("files_lens_card_sprite_implementer", out);
}

#[test]
fn files_lens_card_sprite_orchestrator() {
    let mut app = sprite_app(Role::Orchestrator);
    let out = draw(&mut app, 160, 40);
    assert_sprite_drew(&out, Role::Orchestrator);
    assert_snapshot!("files_lens_card_sprite_orchestrator", out);
}

#[test]
fn files_lens_card_sprite_reviewer() {
    let mut app = sprite_app(Role::Reviewer);
    let out = draw(&mut app, 160, 40);
    assert_sprite_drew(&out, Role::Reviewer);
    assert_snapshot!("files_lens_card_sprite_reviewer", out);
}

#[test]
fn files_lens_card_sprite_docs() {
    let mut app = sprite_app(Role::Docs);
    let out = draw(&mut app, 160, 40);
    assert_sprite_drew(&out, Role::Docs);
    assert_snapshot!("files_lens_card_sprite_docs", out);
}

#[test]
fn files_lens_card_sprite_devops() {
    let mut app = sprite_app(Role::DevOps);
    let out = draw(&mut app, 160, 40);
    assert_sprite_drew(&out, Role::DevOps);
    assert_snapshot!("files_lens_card_sprite_devops", out);
}
