//! Theme and color definitions for the TUI

use ratatui::style::{Color, Modifier, Style};

/// TUI color palette
pub struct Theme;

impl Theme {
    // Primary colors
    pub const PRIMARY: Color = Color::Rgb(99, 102, 241);      // Indigo
    pub const SECONDARY: Color = Color::Rgb(139, 92, 246);    // Purple
    pub const ACCENT: Color = Color::Rgb(59, 130, 246);       // Blue

    // Status colors
    pub const SUCCESS: Color = Color::Rgb(34, 197, 94);       // Green
    pub const WARNING: Color = Color::Rgb(234, 179, 8);       // Yellow
    pub const ERROR: Color = Color::Rgb(239, 68, 68);         // Red
    #[allow(dead_code)] // full palette; not every swatch is used yet
    pub const INFO: Color = Color::Rgb(6, 182, 212);          // Cyan

    // Background colors
    #[allow(dead_code)] // full palette; not every swatch is used yet
    pub const BG_DARK: Color = Color::Rgb(17, 24, 39);        // Dark gray
    pub const BG_MEDIUM: Color = Color::Rgb(31, 41, 55);      // Medium gray
    pub const BG_LIGHT: Color = Color::Rgb(55, 65, 81);       // Light gray

    // Text colors
    pub const TEXT_PRIMARY: Color = Color::Rgb(243, 244, 246); // Light gray
    pub const TEXT_SECONDARY: Color = Color::Rgb(156, 163, 175); // Medium gray
    pub const TEXT_MUTED: Color = Color::Rgb(107, 114, 128);  // Dark gray

    // Borders
    pub const BORDER: Color = Color::Rgb(75, 85, 99);
    pub const BORDER_FOCUSED: Color = Self::PRIMARY;

    // Styles
    pub fn title() -> Style {
        Style::default()
            .fg(Self::TEXT_PRIMARY)
            .add_modifier(Modifier::BOLD)
    }

    pub fn selected() -> Style {
        Style::default()
            .bg(Self::BG_LIGHT)
            .fg(Self::TEXT_PRIMARY)
    }

    pub fn highlight() -> Style {
        Style::default()
            .fg(Self::PRIMARY)
            .add_modifier(Modifier::BOLD)
    }

    pub fn muted() -> Style {
        Style::default().fg(Self::TEXT_MUTED)
    }

    pub fn success() -> Style {
        Style::default().fg(Self::SUCCESS)
    }

    pub fn error() -> Style {
        Style::default().fg(Self::ERROR)
    }

    pub fn warning() -> Style {
        Style::default().fg(Self::WARNING)
    }

    pub fn user_message() -> Style {
        Style::default().fg(Self::ACCENT)
    }

    pub fn assistant_message() -> Style {
        Style::default().fg(Self::TEXT_PRIMARY)
    }

    pub fn skill_call() -> Style {
        Style::default()
            .fg(Self::SECONDARY)
            .add_modifier(Modifier::ITALIC)
    }

    pub fn border() -> Style {
        Style::default().fg(Self::BORDER)
    }

    pub fn border_focused() -> Style {
        Style::default().fg(Self::BORDER_FOCUSED)
    }

    pub fn tab_active() -> Style {
        Style::default()
            .fg(Self::PRIMARY)
            .add_modifier(Modifier::BOLD)
    }

    pub fn tab_inactive() -> Style {
        Style::default().fg(Self::TEXT_MUTED)
    }

    pub fn status_bar() -> Style {
        Style::default()
            .bg(Self::BG_MEDIUM)
            .fg(Self::TEXT_SECONDARY)
    }

    pub fn mock_mode_indicator() -> Style {
        Style::default()
            .fg(Self::WARNING)
            .add_modifier(Modifier::BOLD)
    }
}
