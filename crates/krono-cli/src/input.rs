use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Interacciones del usuario abstraidas del backend de la terminal
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    Refresh,
}

/// Convertir un evento de tecla a una Accion
pub fn map_key(key: KeyEvent) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    match (key.code, key.modifiers) {
        (KeyCode::Char('q') | KeyCode::Esc, KeyModifiers::NONE)
        | (KeyCode::Char('c'), KeyModifiers::CONTROL) => Some(Action::Quit),
        (KeyCode::Char('r'), KeyModifiers::NONE) => Some(Action::Refresh),
        _ => None,
    }
}
