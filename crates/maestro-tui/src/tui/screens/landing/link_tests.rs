//! #1638: Home has no link probe, so after `w` the Link panel has nothing
//! measured. It must not claim `measuring` / `live`, and says `not measured`
//! once. The Link panel is drawn only in the Full tier (>= 140x34), so the
//! Internet + Link monitor is drawn alone into an 80x24 buffer.

use super::{NetworkMeasureState, RenderMode, draw_internet_monitor};
use crate::tui::theme::Theme;
use ratatui::{Terminal, backend::TestBackend};

fn render_monitor_text(state: NetworkMeasureState) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let theme = Theme::dark();
    let mode = RenderMode {
        use_nerd_font: false,
        styled: true,
    };
    terminal
        .draw(|f| draw_internet_monitor(f, f.area(), &theme, mode, state))
        .unwrap();
    let buf = terminal.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn landing_link_not_measured_80x24() {
    let unmeasured = [
        NetworkMeasureState::Measuring { tick: 0 },
        NetworkMeasureState::Measuring { tick: 7 },
        NetworkMeasureState::Last { tick: 3 },
    ];
    for state in unmeasured {
        let text = render_monitor_text(state);
        assert!(!text.contains("measuring"), "{state:?}:\n{text}");
        assert!(!text.contains("live"), "{state:?}:\n{text}");
        assert_eq!(
            text.matches("not measured").count(),
            1,
            "{state:?}:\n{text}"
        );
    }
    insta::assert_snapshot!(render_monitor_text(NetworkMeasureState::Measuring {
        tick: 0
    }));
}
