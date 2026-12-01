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

/// A file changed on disk since the screen loaded it is not overwritten (#1278).
#[test]
fn settings_save_blocked_on_disk_change() {
    // Changed before Ctrl+S: no review, and the block says why.
    let (mut screen, file) = screen_with_config_path();
    screen.config.budget.total_usd = 99.0;
    let theirs = format!(
        "{}\n# edited by someone else\n",
        std::fs::read_to_string(file.path()).unwrap()
    );
    std::fs::write(file.path(), &theirs).unwrap();
    let action = press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(matches!(action, ScreenAction::LogActivity { .. }));
    assert!(
        screen.save_review.is_none(),
        "a changed file must not open the review"
    );
    assert!(screen.save_error_flash.is_some(), "the block must say why");
    assert_eq!(std::fs::read_to_string(file.path()).unwrap(), theirs);

    // Changed after the review opened: the armed Enter is blocked too.
    let (mut screen, file) = screen_with_config_path();
    screen.config.budget.total_usd = 99.0;
    press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(
        screen.save_review.is_some(),
        "setup: review opens on an unchanged file"
    );
    let theirs = format!(
        "{}# changed after review\n",
        std::fs::read_to_string(file.path()).unwrap()
    );
    std::fs::write(file.path(), &theirs).unwrap();
    press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
    press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
    assert!(
        screen.save_error_flash.is_some(),
        "the second Enter must be blocked"
    );
    assert_eq!(std::fs::read_to_string(file.path()).unwrap(), theirs);
}
