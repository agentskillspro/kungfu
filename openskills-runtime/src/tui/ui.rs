//! Main UI rendering for the TUI

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Tabs},
    Frame,
};

use super::app::{App, InputFocus, Tab};
use super::components::StatusBar;
use super::theme::Theme;

/// Render the entire UI
pub fn render(frame: &mut Frame, app: &mut App) {
    let size = frame.area();

    // Main layout: Header, Content, Input, Status bar
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Header with tabs
            Constraint::Min(10),    // Content area
            Constraint::Length(3),  // Input area (for chat)
            Constraint::Length(1),  // Status bar
        ])
        .split(size);

    // Render header with tabs
    render_header(frame, main_chunks[0], app.active_tab, app.config.mock_mode);

    // Render content based on active tab
    match app.active_tab {
        Tab::Chat => {
            app.chat_panel.render(frame, main_chunks[1]);

            // Render chat input
            render_chat_input(frame, main_chunks[2], app);
        }
        Tab::Skills => {
            if app.executor_visible {
                // Split view: skills list and executor
                let skills_chunks = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Percentage(40),
                        Constraint::Percentage(60),
                    ])
                    .split(main_chunks[1]);

                app.skills_panel.render(frame, skills_chunks[0]);
                app.skill_executor.render(
                    frame,
                    skills_chunks[1],
                    app.input_focus == InputFocus::ExecutorInput,
                );
            } else {
                app.skills_panel.render(frame, main_chunks[1]);
            }

            // Empty input area for skills tab
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Theme::border());
            frame.render_widget(block, main_chunks[2]);
        }
    }

    // Render status bar
    StatusBar::render(
        frame,
        main_chunks[3],
        app.active_tab,
        app.input_focus,
        app.config.mock_mode,
    );
}

/// Render the header with tabs
fn render_header(frame: &mut Frame, area: Rect, active_tab: Tab, mock_mode: bool) {
    let titles = vec!["1: Chat", "2: Skills"];
    let selected = match active_tab {
        Tab::Chat => 0,
        Tab::Skills => 1,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Theme::border())
        .title(Span::styled(
            " OpenSkills TUI ",
            Theme::title().add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Create tabs
    let tabs_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(20),
            Constraint::Length(if mock_mode { 12 } else { 0 }),
        ])
        .split(inner);

    let tabs = Tabs::new(titles)
        .select(selected)
        .style(Theme::tab_inactive())
        .highlight_style(Theme::tab_active().add_modifier(Modifier::BOLD))
        .divider(Span::styled(" │ ", Theme::muted()));

    frame.render_widget(tabs, tabs_chunks[0]);

    // Mock mode indicator
    if mock_mode {
        let mock_indicator = Paragraph::new(Line::from(vec![
            Span::styled(" MOCK ", Theme::mock_mode_indicator()),
        ]));
        frame.render_widget(mock_indicator, tabs_chunks[1]);
    }
}

/// Render the chat input area
fn render_chat_input(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.input_focus == InputFocus::ChatInput;

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if focused {
            Theme::border_focused()
        } else {
            Theme::border()
        })
        .title(if focused { " Type message (Enter to send) " } else { " Press 'i' to type " });

    app.chat_input.set_block(block);
    frame.render_widget(&app.chat_input, area);
}
