//! Status bar component

use crate::tui::app::{InputFocus, Tab};
use crate::tui::theme::Theme;

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Status bar component
pub struct StatusBar;

impl StatusBar {
    /// Render the status bar
    pub fn render(
        frame: &mut Frame,
        area: Rect,
        active_tab: Tab,
        input_focus: InputFocus,
        mock_mode: bool,
    ) {
        let mut spans = vec![];

        // Mode indicator
        if mock_mode {
            spans.push(Span::styled(" MOCK ", Theme::mock_mode_indicator()));
            spans.push(Span::raw(" "));
        }

        // Tab indicator
        spans.push(Span::styled(
            match active_tab {
                Tab::Chat => "[1:Chat]",
                Tab::Skills => "[2:Skills]",
            },
            Theme::tab_active(),
        ));
        spans.push(Span::raw(" "));

        // Input focus indicator
        spans.push(Span::styled(
            match input_focus {
                InputFocus::Navigation => "Nav",
                InputFocus::ChatInput => "Input",
                InputFocus::ExecutorInput => "Exec",
            },
            Theme::muted(),
        ));

        // Separator
        spans.push(Span::styled(" │ ", Theme::muted()));

        // Help text based on context
        let help_text = match (active_tab, input_focus) {
            (Tab::Chat, InputFocus::Navigation) => "i:input  1/2:tabs  q:quit",
            (Tab::Chat, InputFocus::ChatInput) => "Enter:send  Esc:cancel  Shift+Enter:newline",
            (Tab::Skills, InputFocus::Navigation) => {
                "↑↓:select  Enter:execute  i:input  1/2:tabs  q:quit"
            }
            (Tab::Skills, InputFocus::ExecutorInput) => "Enter:execute  Esc:cancel",
            _ => "q:quit",
        };

        spans.push(Span::styled(help_text, Theme::muted()));

        let paragraph = Paragraph::new(Line::from(spans)).style(Theme::status_bar());
        frame.render_widget(paragraph, area);
    }
}
