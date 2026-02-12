//! Event handling for the TUI

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Actions that can be triggered by user input
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// No action
    None,
    /// Quit the application
    Quit,
    /// Switch to Chat tab
    SwitchToChat,
    /// Switch to Skills tab
    SwitchToSkills,
    /// Switch to next tab
    NextTab,
    /// Switch to previous tab
    PrevTab,
    /// Move selection up
    Up,
    /// Move selection down
    Down,
    /// Select current item / Execute
    Select,
    /// Send message in chat
    SendMessage,
    /// Execute skill
    ExecuteSkill,
    /// Toggle input focus
    ToggleInput,
    /// Scroll up
    ScrollUp,
    /// Scroll down
    ScrollDown,
    /// Page up
    PageUp,
    /// Page down
    PageDown,
    /// Go to start
    Home,
    /// Go to end
    End,
    /// Clear input
    ClearInput,
    /// Cancel current operation
    Cancel,
    /// Refresh skills list
    Refresh,
    /// Show help
    Help,
    /// Character input (for text areas)
    Char(char),
    /// Backspace
    Backspace,
    /// Delete
    Delete,
    /// Move cursor left
    Left,
    /// Move cursor right
    Right,
    /// New line in input
    NewLine,
}

/// Process a key event into an action
pub fn handle_key_event(key: KeyEvent, in_input_mode: bool) -> Action {
    // Global shortcuts (work regardless of input mode)
    match (key.modifiers, key.code) {
        (KeyModifiers::CONTROL, KeyCode::Char('c')) => return Action::Quit,
        (KeyModifiers::CONTROL, KeyCode::Char('q')) => return Action::Quit,
        _ => {}
    }

    // Input mode - most keys go to text input
    if in_input_mode {
        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Esc) => Action::Cancel,
            (KeyModifiers::NONE, KeyCode::Enter) => Action::SendMessage,
            (KeyModifiers::SHIFT, KeyCode::Enter) => Action::NewLine,
            (KeyModifiers::CONTROL, KeyCode::Enter) => Action::SendMessage,
            (KeyModifiers::NONE, KeyCode::Backspace) => Action::Backspace,
            (KeyModifiers::NONE, KeyCode::Delete) => Action::Delete,
            (KeyModifiers::NONE, KeyCode::Left) => Action::Left,
            (KeyModifiers::NONE, KeyCode::Right) => Action::Right,
            (KeyModifiers::NONE, KeyCode::Up) => Action::Up,
            (KeyModifiers::NONE, KeyCode::Down) => Action::Down,
            (KeyModifiers::NONE, KeyCode::Home) => Action::Home,
            (KeyModifiers::NONE, KeyCode::End) => Action::End,
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => Action::ClearInput,
            (KeyModifiers::NONE, KeyCode::Tab) => Action::ToggleInput,
            (_, KeyCode::Char(c)) => Action::Char(c),
            _ => Action::None,
        }
    } else {
        // Navigation mode
        match (key.modifiers, key.code) {
            // Tab switching
            (KeyModifiers::NONE, KeyCode::Char('1')) => Action::SwitchToChat,
            (KeyModifiers::NONE, KeyCode::Char('2')) => Action::SwitchToSkills,
            (KeyModifiers::NONE, KeyCode::Tab) => Action::NextTab,
            (KeyModifiers::SHIFT, KeyCode::Tab) => Action::PrevTab,

            // Navigation
            (KeyModifiers::NONE, KeyCode::Up) | (KeyModifiers::NONE, KeyCode::Char('k')) => {
                Action::Up
            }
            (KeyModifiers::NONE, KeyCode::Down) | (KeyModifiers::NONE, KeyCode::Char('j')) => {
                Action::Down
            }
            (KeyModifiers::NONE, KeyCode::PageUp) => Action::PageUp,
            (KeyModifiers::NONE, KeyCode::PageDown) => Action::PageDown,
            (KeyModifiers::NONE, KeyCode::Home) | (KeyModifiers::NONE, KeyCode::Char('g')) => {
                Action::Home
            }
            (KeyModifiers::SHIFT, KeyCode::Char('G')) => Action::End,

            // Actions
            (KeyModifiers::NONE, KeyCode::Enter) => Action::Select,
            (KeyModifiers::NONE, KeyCode::Char(' ')) => Action::Select,
            (KeyModifiers::NONE, KeyCode::Char('e')) => Action::ExecuteSkill,
            (KeyModifiers::NONE, KeyCode::Char('i')) => Action::ToggleInput,
            (KeyModifiers::NONE, KeyCode::Char('r')) => Action::Refresh,
            (KeyModifiers::NONE, KeyCode::Char('?')) => Action::Help,
            (KeyModifiers::NONE, KeyCode::Char('q')) => Action::Quit,
            (KeyModifiers::NONE, KeyCode::Esc) => Action::Cancel,

            // Scrolling
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => Action::ScrollUp,
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => Action::ScrollDown,

            _ => Action::None,
        }
    }
}
