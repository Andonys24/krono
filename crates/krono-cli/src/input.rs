use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use krono_core::{ProcessAction, ProcessSortBy};

/// Modo de interaccion actual en la TUI
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    ConfirmAction,
}

/// Interacciones del usuario abstraidas del backend de la terminal
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    Escape,
    Refresh,
    ToggleFocus,
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    SelectFirst,
    SelectLast,
    SortBy(ProcessSortBy),
    ToggleSortDirection,
    EnterSearch,
    SearchChar(char),
    SearchBackspace,
    ConfirmSearch,
    CancelSearch,
    RequestProcess(ProcessAction),
    ConfirmProcess,
    CancelProcess,
}

/// Convertir un evento de tecla a una Accion segun el modo actual
pub fn map_key(key: KeyEvent, mode: InputMode) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    // Salida de emergencia disponible en cualquier modo
    if matches!(
        (key.code, key.modifiers),
        (KeyCode::Char('c'), KeyModifiers::CONTROL)
    ) {
        return Some(Action::Quit);
    }

    match mode {
        InputMode::Normal => map_normal_key(key),
        InputMode::Search => map_search_key(key),
        InputMode::ConfirmAction => map_confirm_key(key),
    }
}

fn map_normal_key(key: KeyEvent) -> Option<Action> {
    match (key.code, key.modifiers) {
        (KeyCode::Char('q'), KeyModifiers::NONE) => Some(Action::Quit),
        (KeyCode::Esc, KeyModifiers::NONE) => Some(Action::Escape),
        (KeyCode::Char('r'), KeyModifiers::NONE) => Some(Action::Refresh),

        (KeyCode::Up | KeyCode::Char('k'), KeyModifiers::NONE) => Some(Action::MoveUp),
        (KeyCode::Down | KeyCode::Char('j'), KeyModifiers::NONE) => Some(Action::MoveDown),
        (KeyCode::PageUp, KeyModifiers::NONE) => Some(Action::PageUp),
        (KeyCode::PageDown, KeyModifiers::NONE) => Some(Action::PageDown),
        (KeyCode::Home | KeyCode::Char('g'), KeyModifiers::NONE) => Some(Action::SelectFirst),
        (KeyCode::End, KeyModifiers::NONE) | (KeyCode::Char('G'), KeyModifiers::SHIFT) => {
            Some(Action::SelectLast)
        }
        (KeyCode::Tab, KeyModifiers::NONE)
        | (KeyCode::BackTab, KeyModifiers::SHIFT | KeyModifiers::NONE) => Some(Action::ToggleFocus),

        (KeyCode::Char('c'), KeyModifiers::NONE) => Some(Action::SortBy(ProcessSortBy::Cpu)),
        (KeyCode::Char('m'), KeyModifiers::NONE) => Some(Action::SortBy(ProcessSortBy::Memory)),
        (KeyCode::Char('p'), KeyModifiers::NONE) => Some(Action::SortBy(ProcessSortBy::Pid)),
        (KeyCode::Char('n'), KeyModifiers::NONE) => Some(Action::SortBy(ProcessSortBy::Name)),
        (KeyCode::Char('s'), KeyModifiers::NONE) => Some(Action::ToggleSortDirection),

        // Aceptar NONE | SHIFT para teclados ES/LatAm `/` se escribe con Shift+7.
        (KeyCode::Char('/'), KeyModifiers::NONE | KeyModifiers::SHIFT) => Some(Action::EnterSearch),

        (KeyCode::Char('t'), KeyModifiers::NONE) => {
            Some(Action::RequestProcess(ProcessAction::Terminate))
        }
        (KeyCode::Char('x') | KeyCode::Delete, KeyModifiers::NONE) => {
            Some(Action::RequestProcess(ProcessAction::Kill))
        }

        _ => None,
    }
}

fn map_search_key(key: KeyEvent) -> Option<Action> {
    match (key.code, key.modifiers) {
        (KeyCode::Esc, KeyModifiers::NONE) => Some(Action::CancelSearch),
        (KeyCode::Enter, KeyModifiers::NONE) => Some(Action::ConfirmSearch),
        (KeyCode::Backspace, KeyModifiers::NONE) => Some(Action::SearchBackspace),
        (KeyCode::Char(ch), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
            Some(Action::SearchChar(ch))
        }
        _ => None,
    }
}

fn map_confirm_key(key: KeyEvent) -> Option<Action> {
    match (key.code, key.modifiers) {
        (KeyCode::Char('s' | 'S' | 'y' | 'Y'), KeyModifiers::NONE | KeyModifiers::SHIFT)
        | (KeyCode::Enter, KeyModifiers::NONE) => Some(Action::ConfirmProcess),
        (KeyCode::Char('n' | 'N'), KeyModifiers::NONE | KeyModifiers::SHIFT)
        | (KeyCode::Esc, KeyModifiers::NONE) => Some(Action::CancelProcess),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn maps_navigation_sorting_and_spanish_slash() {
        assert_eq!(
            map_key(press(KeyCode::Down, KeyModifiers::NONE), InputMode::Normal),
            Some(Action::MoveDown)
        );
        assert_eq!(
            map_key(
                press(KeyCode::Char('m'), KeyModifiers::NONE),
                InputMode::Normal
            ),
            Some(Action::SortBy(ProcessSortBy::Memory))
        );
        assert_eq!(
            map_key(
                press(KeyCode::Char('/'), KeyModifiers::SHIFT),
                InputMode::Normal
            ),
            Some(Action::EnterSearch)
        );
        assert_eq!(
            map_key(press(KeyCode::Tab, KeyModifiers::NONE), InputMode::Normal),
            Some(Action::ToggleFocus)
        );
    }

    #[test]
    fn search_mode_treats_command_letters_as_text() {
        assert_eq!(
            map_key(
                press(KeyCode::Char('q'), KeyModifiers::NONE),
                InputMode::Search
            ),
            Some(Action::SearchChar('q'))
        );
        assert_eq!(
            map_key(
                press(KeyCode::Char('X'), KeyModifiers::SHIFT),
                InputMode::Search
            ),
            Some(Action::SearchChar('X'))
        );
        assert_eq!(
            map_key(press(KeyCode::Esc, KeyModifiers::NONE), InputMode::Search),
            Some(Action::CancelSearch)
        );
    }

    #[test]
    fn ctrl_c_quits_in_every_mode() {
        let ctrl_c = press(KeyCode::Char('c'), KeyModifiers::CONTROL);
        for mode in [
            InputMode::Normal,
            InputMode::Search,
            InputMode::ConfirmAction,
        ] {
            assert_eq!(map_key(ctrl_c, mode), Some(Action::Quit));
        }
    }

    #[test]
    fn ignores_release_events() {
        let mut release = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(map_key(release, InputMode::Normal), None);
    }
}
