//! Chat panel component

use crate::tui::services::{ChatMessage, MessageRole, SkillCall, SkillCallStatus};
use crate::tui::theme::Theme;

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap},
    Frame,
};

/// Chat panel state
pub struct ChatPanel {
    /// Chat messages
    pub messages: Vec<ChatMessage>,
    /// Pending skill calls (being executed)
    pub pending_skill_calls: Vec<SkillCall>,
    /// Scroll offset
    pub scroll_offset: u16,
    /// Total content height (calculated during render)
    content_height: u16,
    /// Viewport height
    viewport_height: u16,
}

impl ChatPanel {
    pub fn new() -> Self {
        Self {
            messages: vec![ChatMessage {
                role: MessageRole::System,
                content: "Welcome to KungFu TUI Demo!\n\n\
                        This is running in mock mode. Try:\n\
                        - 'Echo hello world' to see skill invocation\n\
                        - 'What skills are available?' to list skills\n\
                        - Press 'i' to start typing, Enter to send\n\
                        - Press '2' to switch to Skills tab"
                    .to_string(),
                skill_call: None,
            }],
            pending_skill_calls: Vec::new(),
            scroll_offset: 0,
            content_height: 0,
            viewport_height: 0,
        }
    }

    /// Add a message to the chat
    pub fn add_message(&mut self, message: ChatMessage) {
        self.messages.push(message);
        // Auto-scroll to bottom
        self.scroll_to_bottom();
    }

    /// Add a pending skill call
    pub fn add_pending_skill_call(&mut self, call: SkillCall) {
        self.pending_skill_calls.push(call);
    }

    /// Mark a skill call as completed
    pub fn complete_skill_call(&mut self, completed_call: SkillCall) {
        // Find and update the pending call
        if let Some(call) = self
            .pending_skill_calls
            .iter_mut()
            .find(|c| c.skill_name == completed_call.skill_name)
        {
            call.result = completed_call.result;
            call.duration_ms = completed_call.duration_ms;
            call.status = completed_call.status;
        }
    }

    /// Scroll up by n lines
    pub fn scroll_up(&mut self, n: u16) {
        self.scroll_offset = self.scroll_offset.saturating_sub(n);
    }

    /// Scroll down by n lines
    pub fn scroll_down(&mut self, n: u16) {
        let max_scroll = self.content_height.saturating_sub(self.viewport_height);
        self.scroll_offset = (self.scroll_offset + n).min(max_scroll);
    }

    /// Scroll to the bottom
    pub fn scroll_to_bottom(&mut self) {
        let max_scroll = self.content_height.saturating_sub(self.viewport_height);
        self.scroll_offset = max_scroll;
    }

    /// Render the chat panel
    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Theme::border())
            .title(" Chat ");

        let inner_area = block.inner(area);
        self.viewport_height = inner_area.height;

        // Build chat content
        let mut lines: Vec<Line> = Vec::new();

        for message in &self.messages {
            // Add spacing between messages
            if !lines.is_empty() {
                lines.push(Line::from(""));
            }

            // Role indicator
            let (role_text, role_style) = match message.role {
                MessageRole::User => ("You", Theme::user_message()),
                MessageRole::Assistant => ("Assistant", Theme::assistant_message()),
                MessageRole::System => ("System", Theme::muted()),
            };

            lines.push(Line::from(vec![
                Span::styled(
                    format!("── {} ", role_text),
                    role_style.add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "─".repeat((inner_area.width as usize).saturating_sub(role_text.len() + 4)),
                    Theme::muted(),
                ),
            ]));

            // Message content
            for line in message.content.lines() {
                lines.push(Line::from(Span::styled(
                    format!("  {}", line),
                    match message.role {
                        MessageRole::User => Theme::user_message(),
                        MessageRole::Assistant => Style::default().fg(Theme::TEXT_PRIMARY),
                        MessageRole::System => Theme::muted(),
                    },
                )));
            }

            // Skill call indicator
            if let Some(ref call) = message.skill_call {
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("  ┌─ Skill: ", Theme::skill_call()),
                    Span::styled(&call.skill_name, Theme::highlight()),
                    match call.status {
                        SkillCallStatus::Pending => Span::styled(" [pending]", Theme::warning()),
                        SkillCallStatus::Running => Span::styled(" [running...]", Theme::warning()),
                        SkillCallStatus::Completed => {
                            if let Some(ms) = call.duration_ms {
                                Span::styled(format!(" [{}ms]", ms), Theme::success())
                            } else {
                                Span::styled(" [done]", Theme::success())
                            }
                        }
                        SkillCallStatus::Error => Span::styled(" [error]", Theme::error()),
                    },
                ]));

                // Show arguments
                let args_str = serde_json::to_string(&call.arguments).unwrap_or_default();
                if args_str.len() < 60 {
                    lines.push(Line::from(Span::styled(
                        format!("  │ Args: {}", args_str),
                        Theme::muted(),
                    )));
                } else {
                    lines.push(Line::from(Span::styled(
                        format!("  │ Args: {}...", &args_str[..57]),
                        Theme::muted(),
                    )));
                }

                // Show result if completed
                if let Some(ref result) = call.result {
                    let result_str = serde_json::to_string(result).unwrap_or_default();
                    if result_str.len() < 60 {
                        lines.push(Line::from(Span::styled(
                            format!("  │ Result: {}", result_str),
                            Theme::success(),
                        )));
                    } else {
                        lines.push(Line::from(Span::styled(
                            format!("  │ Result: {}...", &result_str[..57]),
                            Theme::success(),
                        )));
                    }
                }

                lines.push(Line::from(Span::styled(
                    "  └────────────────",
                    Theme::skill_call(),
                )));
            }
        }

        // Show pending skill calls
        for call in &self.pending_skill_calls {
            if call.status == SkillCallStatus::Running {
                lines.push(Line::from(""));
                lines.push(Line::from(vec![
                    Span::styled("  ⏳ Executing skill: ", Theme::warning()),
                    Span::styled(&call.skill_name, Theme::highlight()),
                    Span::styled("...", Theme::warning()),
                ]));
            }
        }

        self.content_height = lines.len() as u16;

        let text = Text::from(lines);
        let paragraph = Paragraph::new(text)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((self.scroll_offset, 0));

        frame.render_widget(paragraph, area);

        // Render scrollbar if needed
        if self.content_height > self.viewport_height {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("▲"))
                .end_symbol(Some("▼"));

            let mut scrollbar_state = ScrollbarState::new(self.content_height as usize)
                .position(self.scroll_offset as usize)
                .viewport_content_length(self.viewport_height as usize);

            frame.render_stateful_widget(
                scrollbar,
                area.inner(ratatui::layout::Margin {
                    vertical: 1,
                    horizontal: 0,
                }),
                &mut scrollbar_state,
            );
        }
    }
}

impl Default for ChatPanel {
    fn default() -> Self {
        Self::new()
    }
}
