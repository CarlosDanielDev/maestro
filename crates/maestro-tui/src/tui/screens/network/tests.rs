use super::*;
use ratatui::{Terminal, backend::TestBackend};

struct FakeProbe(ProbeResult);

impl NetworkProbe for FakeProbe {
    fn measure(&self) -> ProbeResult {
        self.0.clone()
    }
}

fn measured() -> ProbeReading {
    ProbeReading {
        reach: Some(Reach::Reached),
        latency: Some(Duration::from_millis(42)),
        auth: Auth::SignedIn,
    }
}

/// Every cell of an 80x24 draw, one line per row.
fn rendered(screen: &mut NetworkScreen) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let theme = Theme::dark();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn network_view_shows_fake_probe_rows() {
    let mut screen = NetworkScreen::new();
    screen.set_result(FakeProbe(Ok(measured())).measure());

    let text = rendered(&mut screen);
    assert!(text.contains("Reachability"), "{text}");
    assert!(text.contains("reached"), "{text}");
    assert!(text.contains("42 ms"), "{text}");
    assert!(text.contains("signed in"), "{text}");
}

#[test]
fn network_view_shows_unmeasured_fields_as_not_measured() {
    let mut screen = NetworkScreen::new();
    screen.set_result(Ok(ProbeReading {
        reach: None,
        latency: None,
        auth: Auth::NotSignedIn,
    }));

    let text = rendered(&mut screen);
    assert!(text.contains("not signed in"), "{text}");
    assert!(text.contains("not measured"), "{text}");
    assert!(!text.contains(" ms"), "{text}");
}

#[test]
fn network_view_measuring_shows_no_number() {
    let mut screen = NetworkScreen::new();

    let text = rendered(&mut screen);
    assert!(text.contains("measuring"), "{text}");
    assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
}

#[test]
fn network_view_probe_failure_is_not_measured() {
    let mut screen = NetworkScreen::new();
    screen.set_result(FakeProbe(Err("gh is not installed".into())).measure());

    let text = rendered(&mut screen);
    assert!(text.contains("not measured"), "{text}");
    assert!(text.contains("gh is not installed"), "{text}");
    assert!(!text.contains("measuring"), "{text}");
    assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
}

#[test]
fn network_view_measured_80x24() {
    let mut screen = NetworkScreen::new();
    screen.set_result(Ok(measured()));

    insta::assert_snapshot!("network_view_measured_80x24", rendered(&mut screen));
}
