//! Ctrl+S reviews the change, and only a second Enter writes it (#1278).

use super::*;

fn press(screen: &mut SettingsScreen, code: KeyCode, modifiers: KeyModifiers) -> ScreenAction {
    screen.handle_input(
        &Event::Key(KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }),
        InputMode::Normal,
    )
}

#[test]
fn settings_save_review_armed() {
    let (mut screen, file) = screen_with_config_path();
    screen.config.budget.total_usd = 99.0;
    let before = std::fs::read_to_string(file.path()).unwrap();

    // Ctrl+S opens the review and writes nothing.
    press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(screen.save_review.is_some(), "Ctrl+S must open the review");
    assert_eq!(std::fs::read_to_string(file.path()).unwrap(), before);

    // The first Enter arms the save and still writes nothing.
    let armed = press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(armed, ScreenAction::None));
    assert!(screen.save_review.is_some());
    assert_eq!(std::fs::read_to_string(file.path()).unwrap(), before);

    // The second Enter within the window writes and closes the review.
    let saved = press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(saved, ScreenAction::UpdateConfig(_)));
    assert!(screen.save_review.is_none());
    assert!(
        std::fs::read_to_string(file.path())
            .unwrap()
            .contains("total_usd = 99"),
        "the reviewed value must reach the file"
    );
}
