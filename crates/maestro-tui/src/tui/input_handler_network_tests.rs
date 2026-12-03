//! #1491: the palette `network` entry opens the Network diagnostics screen
//! (a crumb screen, Esc goes back), not the old "not built yet" toast.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::handle_key;
use crate::tui::app::TuiMode;

async fn press(app: &mut crate::tui::app::App, code: KeyCode, mods: KeyModifiers) {
    handle_key(app, KeyEvent::new(code, mods)).await;
}

#[tokio::test]
async fn network_palette_opens_view() {
    let mut app = crate::tui::make_test_app("maestro-network-palette-test");
    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    for c in "network".chars() {
        press(&mut app, KeyCode::Char(c), KeyModifiers::NONE).await;
    }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE).await;

    assert_eq!(app.tui_mode, TuiMode::Network);
    assert!(
        app.screen_state.network_screen.is_some(),
        "the mode alone is not the view: the screen must be built too"
    );
}

/// Counts `measure` calls, so a test can prove nothing ran inline.
struct CountingProbe(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl crate::tui::screens::network::NetworkProbe for CountingProbe {
    fn measure(&self) -> crate::tui::screens::network::ProbeResult {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err("counted".into())
    }
}

#[tokio::test]
async fn network_open_does_not_run_probe_inline() {
    use std::sync::{Arc, atomic::AtomicUsize, atomic::Ordering};

    let mut app = crate::tui::make_test_app("maestro-network-probe-inline-test");
    let calls = Arc::new(AtomicUsize::new(0));
    app.network_probe = Arc::new(CountingProbe(Arc::clone(&calls)));
    app.pending_commands.clear();

    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    for c in "network".chars() {
        press(&mut app, KeyCode::Char(c), KeyModifiers::NONE).await;
    }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE).await;

    let theme = crate::tui::theme::Theme::dark();
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    let screen = app.screen_state.network_screen.as_mut().expect("screen");
    terminal
        .draw(|f| crate::tui::screens::Screen::draw(screen, f, f.area(), &theme))
        .unwrap();
    press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE).await;

    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "draw and input never probe"
    );
    assert!(
        app.pending_commands
            .iter()
            .any(|c| matches!(c, crate::tui::app::TuiCommand::RunNetworkProbe(_))),
        "opening the screen queues the probe for a background task"
    );
}

#[tokio::test]
async fn network_probe_result_reaches_the_open_screen() {
    use crate::tui::screens::network::{Auth, ProbeReading, Reach};

    let mut app = crate::tui::make_test_app("maestro-network-probe-result-test");
    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    for c in "network".chars() {
        press(&mut app, KeyCode::Char(c), KeyModifiers::NONE).await;
    }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE).await;
    app.gh_auth_ok = false;
    let id = queued_probe_id(&app);

    app.handle_data_event(crate::tui::app::TuiDataEvent::NetworkProbed(
        id,
        Ok(ProbeReading {
            reach: Some(Reach::Reached),
            latency: Some(std::time::Duration::from_millis(7)),
            auth: Auth::SignedIn,
        }),
    ));

    let text = draw_network(&mut app);
    assert!(text.contains("7 ms"), "{text}");
    assert!(app.gh_auth_ok, "a signed-in probe is a gh call that worked");
}

async fn open_network(app: &mut crate::tui::app::App) {
    press(app, KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    for c in "network".chars() {
        press(app, KeyCode::Char(c), KeyModifiers::NONE).await;
    }
    press(app, KeyCode::Enter, KeyModifiers::NONE).await;
}

/// The id of the last probe the app queued.
fn queued_probe_id(app: &crate::tui::app::App) -> u64 {
    app.pending_commands
        .iter()
        .rev()
        .find_map(|c| match c {
            crate::tui::app::TuiCommand::RunNetworkProbe(id) => Some(*id),
            _ => None,
        })
        .expect("opening the screen queues a probe")
}

fn draw_network(app: &mut crate::tui::app::App) -> String {
    let theme = crate::tui::theme::Theme::dark();
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    let screen = app.screen_state.network_screen.as_mut().expect("screen");
    terminal
        .draw(|f| crate::tui::screens::Screen::draw(screen, f, f.area(), &theme))
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

/// #1636: close and reopen the view before the first probe answers. The
/// first probe's result must not fill the new screen.
#[tokio::test]
async fn network_stale_probe_result_is_dropped() {
    use crate::tui::app::TuiDataEvent::NetworkProbed;
    use crate::tui::screens::network::{Auth, ProbeReading, Reach};

    let reading = |ms| {
        Ok(ProbeReading {
            reach: Some(Reach::Reached),
            latency: Some(std::time::Duration::from_millis(ms)),
            auth: Auth::SignedIn,
        })
    };
    let mut app = crate::tui::make_test_app("maestro-network-stale-probe-test");
    open_network(&mut app).await;
    let first = queued_probe_id(&app);
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE).await;
    assert!(app.screen_state.network_screen.is_none(), "Esc closes it");
    open_network(&mut app).await;
    let second = queued_probe_id(&app);
    assert_ne!(first, second, "each opened screen starts its own probe");

    app.handle_data_event(NetworkProbed(first, reading(7)));
    let text = draw_network(&mut app);
    assert!(
        !text.contains("7 ms"),
        "stale result filled the screen: {text}"
    );
    assert!(text.contains("measuring"), "{text}");

    app.handle_data_event(NetworkProbed(second, reading(9)));
    let text = draw_network(&mut app);
    assert!(text.contains("9 ms"), "{text}");
}
