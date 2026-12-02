//! #1615: the Home milestone bar must draw at 80x24, the smallest size the
//! app runs at.

use ratatui::{Terminal, backend::TestBackend};

use super::{HomeScreen, MilestoneStats, ProjectInfo, ProjectStats};
use crate::tui::screens::Screen;
use crate::tui::theme::Theme;

#[test]
fn milestone_bar_renders_at_80x24() {
    let mut screen = HomeScreen::new(
        ProjectInfo {
            repo: "owner/repo".to_string(),
            branch: "main".to_string(),
            username: None,
        },
        vec![],
        vec![],
    );
    screen.stats = ProjectStats {
        loaded: true,
        milestone_active: Some(MilestoneStats {
            title: "v9.9 Launch".to_string(),
            closed: 3,
            total: 4,
        }),
        ..Default::default()
    };
    let theme = Theme::default();
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| screen.draw(f, f.area(), &theme)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let text: Vec<String> = (0..24)
        .map(|y| (0..80).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    assert!(
        text.iter().any(|row| row.contains("v9.9 Launch")),
        "milestone bar not drawn at 80x24:\n{}",
        text.join("\n")
    );
}
