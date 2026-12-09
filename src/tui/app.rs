//! Main TUI application state and event loop

use std::io::{self, Stdout};
use std::sync::Arc;
use std::time::Duration;

use crossterm::{
    event::{self, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc;
use tui_textarea::TextArea;

use super::components::{ChatPanel, SkillExecutor, SkillsPanel};
use super::events::{handle_key_event, Action};
use super::services::{
    ChatMessage, ChatService, LlmProvider, MessageRole, MockLlmProvider, SkillCall,
};
use super::ui;
use super::TuiConfig;
use crate::error::{Error, Result};
use crate::registry::SkillRegistry;
use crate::skill::SkillMetadata;

/// Active tab in the TUI
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Chat,
    Skills,
}

/// Input focus state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputFocus {
    /// Not in input mode
    Navigation,
    /// Chat input
    ChatInput,
    /// Skill executor input
    ExecutorInput,
}

/// Main TUI application
pub struct App {
    /// Configuration
    pub config: TuiConfig,
    /// Current tab
    pub active_tab: Tab,
    /// Input focus state
    pub input_focus: InputFocus,
    /// Whether the app is running
    pub running: bool,

    // Chat state
    pub chat_panel: ChatPanel,
    pub chat_input: TextArea<'static>,

    // Skills state
    pub skills_panel: SkillsPanel,
    pub skill_executor: SkillExecutor,
    pub executor_visible: bool,

    // Services
    pub chat_service: ChatService,
    pub registry: Arc<SkillRegistry>,

    // Async channels for background tasks
    pub message_rx: mpsc::Receiver<ChatServiceMessage>,
    #[allow(dead_code)] // retained for the async chat-service wiring (deferred)
    pub message_tx: mpsc::Sender<ChatServiceMessage>,
}

/// Messages from background chat service
#[derive(Debug)]
// Streaming variants emitted by the async chat service, wired incrementally.
#[allow(dead_code)]
pub enum ChatServiceMessage {
    /// Streaming text chunk
    TextChunk(String),
    /// Skill call started
    SkillCallStarted(SkillCall),
    /// Skill call completed
    SkillCallCompleted(SkillCall),
    /// Response complete
    Done,
    /// Error occurred
    Error(String),
}

impl App {
    /// Create a new App instance
    pub fn new(config: TuiConfig) -> Result<Self> {
        // Load skill registry
        let registry = Arc::new(SkillRegistry::new(config.skills_dir.clone())?);

        // Create chat service with appropriate provider
        let provider: Box<dyn LlmProvider> = if config.mock_mode {
            Box::new(MockLlmProvider::new())
        } else {
            // For now, use mock provider - real OpenAI provider would go here
            Box::new(MockLlmProvider::new())
        };

        let chat_service = ChatService::new(provider, registry.clone());

        // Create async channels
        let (message_tx, message_rx) = mpsc::channel(100);

        // Initialize chat input
        let mut chat_input = TextArea::default();
        chat_input.set_cursor_line_style(ratatui::style::Style::default());
        chat_input
            .set_placeholder_text("Type your message... (Enter to send, Shift+Enter for newline)");

        // Get skills for the panel
        let skills: Vec<SkillMetadata> = registry.list();

        Ok(Self {
            config,
            active_tab: Tab::Chat,
            input_focus: InputFocus::Navigation,
            running: true,
            chat_panel: ChatPanel::new(),
            chat_input,
            skills_panel: SkillsPanel::new(skills),
            skill_executor: SkillExecutor::new(),
            executor_visible: false,
            chat_service,
            registry,
            message_rx,
            message_tx,
        })
    }

    /// Run the TUI event loop
    pub async fn run(&mut self) -> Result<()> {
        // Setup terminal
        enable_raw_mode()
            .map_err(|e| Error::Internal(format!("Failed to enable raw mode: {}", e)))?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)
            .map_err(|e| Error::Internal(format!("Failed to enter alternate screen: {}", e)))?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)
            .map_err(|e| Error::Internal(format!("Failed to create terminal: {}", e)))?;

        // Main event loop
        let result = self.event_loop(&mut terminal).await;

        // Restore terminal
        disable_raw_mode().ok();
        execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
        terminal.show_cursor().ok();

        result
    }

    /// Main event loop
    async fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    ) -> Result<()> {
        while self.running {
            // Draw UI
            terminal
                .draw(|f| ui::render(f, self))
                .map_err(|e| Error::Internal(format!("Failed to draw: {}", e)))?;

            // Poll for events with timeout
            if event::poll(Duration::from_millis(50))
                .map_err(|e| Error::Internal(format!("Event poll error: {}", e)))?
            {
                if let Event::Key(key) = event::read()
                    .map_err(|e| Error::Internal(format!("Event read error: {}", e)))?
                {
                    let in_input_mode = self.input_focus != InputFocus::Navigation;
                    let action = handle_key_event(key, in_input_mode);
                    self.handle_action(action).await?;
                }
            }

            // Process any pending async messages
            self.process_messages().await;
        }

        Ok(())
    }

    /// Handle an action
    async fn handle_action(&mut self, action: Action) -> Result<()> {
        match action {
            Action::Quit => {
                self.running = false;
            }
            Action::SwitchToChat => {
                self.active_tab = Tab::Chat;
                self.executor_visible = false;
            }
            Action::SwitchToSkills => {
                self.active_tab = Tab::Skills;
            }
            Action::NextTab => {
                self.active_tab = match self.active_tab {
                    Tab::Chat => Tab::Skills,
                    Tab::Skills => Tab::Chat,
                };
                if self.active_tab == Tab::Chat {
                    self.executor_visible = false;
                }
            }
            Action::PrevTab => {
                self.active_tab = match self.active_tab {
                    Tab::Chat => Tab::Skills,
                    Tab::Skills => Tab::Chat,
                };
                if self.active_tab == Tab::Chat {
                    self.executor_visible = false;
                }
            }
            Action::ToggleInput => {
                self.input_focus = match self.input_focus {
                    InputFocus::Navigation => match self.active_tab {
                        Tab::Chat => InputFocus::ChatInput,
                        Tab::Skills if self.executor_visible => InputFocus::ExecutorInput,
                        Tab::Skills => InputFocus::Navigation,
                    },
                    _ => InputFocus::Navigation,
                };
            }
            Action::Cancel => {
                self.input_focus = InputFocus::Navigation;
                if self.executor_visible {
                    self.executor_visible = false;
                }
            }
            Action::Up => match (self.active_tab, self.input_focus) {
                (Tab::Skills, InputFocus::Navigation) => {
                    self.skills_panel.select_previous();
                }
                (Tab::Chat, InputFocus::Navigation) => {
                    self.chat_panel.scroll_up(1);
                }
                (_, InputFocus::ChatInput) => {
                    self.chat_input.move_cursor(tui_textarea::CursorMove::Up);
                }
                (_, InputFocus::ExecutorInput) => {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::Up);
                }
            },
            Action::Down => match (self.active_tab, self.input_focus) {
                (Tab::Skills, InputFocus::Navigation) => {
                    self.skills_panel.select_next();
                }
                (Tab::Chat, InputFocus::Navigation) => {
                    self.chat_panel.scroll_down(1);
                }
                (_, InputFocus::ChatInput) => {
                    self.chat_input.move_cursor(tui_textarea::CursorMove::Down);
                }
                (_, InputFocus::ExecutorInput) => {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::Down);
                }
            },
            Action::Select => {
                if self.active_tab == Tab::Skills && self.input_focus == InputFocus::Navigation {
                    if let Some(skill) = self.skills_panel.selected_skill() {
                        self.skill_executor.set_skill(skill.clone());
                        self.executor_visible = true;
                        self.input_focus = InputFocus::ExecutorInput;
                    }
                }
            }
            Action::ExecuteSkill => {
                if self.executor_visible {
                    self.execute_skill().await?;
                }
            }
            Action::SendMessage => {
                if self.input_focus == InputFocus::ChatInput {
                    self.send_chat_message().await?;
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.execute_skill().await?;
                }
            }
            Action::Char(c) => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.insert_char(c);
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor.input.insert_char(c);
                }
            }
            Action::Backspace => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.delete_char();
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor.input.delete_char();
                }
            }
            Action::Delete => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.delete_next_char();
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor.input.delete_next_char();
                }
            }
            Action::Left => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.move_cursor(tui_textarea::CursorMove::Back);
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::Back);
                }
            }
            Action::Right => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input
                        .move_cursor(tui_textarea::CursorMove::Forward);
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::Forward);
                }
            }
            Action::Home => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.move_cursor(tui_textarea::CursorMove::Head);
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::Head);
                }
            }
            Action::End => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.move_cursor(tui_textarea::CursorMove::End);
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor
                        .input
                        .move_cursor(tui_textarea::CursorMove::End);
                }
            }
            Action::ClearInput => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.select_all();
                    self.chat_input.cut();
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor.input.select_all();
                    self.skill_executor.input.cut();
                }
            }
            Action::NewLine => {
                if self.input_focus == InputFocus::ChatInput {
                    self.chat_input.insert_newline();
                } else if self.input_focus == InputFocus::ExecutorInput {
                    self.skill_executor.input.insert_newline();
                }
            }
            Action::Refresh => {
                // Reload skills
                let skills: Vec<SkillMetadata> = self.registry.list();
                self.skills_panel = SkillsPanel::new(skills);
            }
            Action::ScrollUp => {
                self.chat_panel.scroll_up(5);
            }
            Action::ScrollDown => {
                self.chat_panel.scroll_down(5);
            }
            Action::PageUp => {
                self.chat_panel.scroll_up(20);
            }
            Action::PageDown => {
                self.chat_panel.scroll_down(20);
            }
            Action::Help | Action::None => {}
        }

        Ok(())
    }

    /// Send a chat message
    async fn send_chat_message(&mut self) -> Result<()> {
        let content: String = self.chat_input.lines().join("\n");
        if content.trim().is_empty() {
            return Ok(());
        }

        // Clear input
        self.chat_input.select_all();
        self.chat_input.cut();

        // Add user message
        self.chat_panel.add_message(ChatMessage {
            role: MessageRole::User,
            content: content.clone(),
            skill_call: None,
        });

        // Get response from chat service
        let response = self.chat_service.send_message(&content).await;

        // Add assistant response
        self.chat_panel.add_message(ChatMessage {
            role: MessageRole::Assistant,
            content: response.content,
            skill_call: response.skill_call,
        });

        Ok(())
    }

    /// Execute the current skill
    async fn execute_skill(&mut self) -> Result<()> {
        let Some(skill) = self.skill_executor.current_skill.clone() else {
            return Ok(());
        };

        let input_text: String = self.skill_executor.input.lines().join("\n");

        // Parse input as JSON
        let input_json: serde_json::Value = match serde_json::from_str(&input_text) {
            Ok(v) => v,
            Err(e) => {
                self.skill_executor
                    .set_error(format!("Invalid JSON: {}", e));
                return Ok(());
            }
        };

        // Execute the skill
        self.skill_executor.set_loading(true);

        let result = self
            .chat_service
            .execute_skill(&skill.name, input_json)
            .await;

        self.skill_executor.set_loading(false);

        match result {
            Ok(output) => {
                self.skill_executor.set_result(output);
            }
            Err(e) => {
                self.skill_executor.set_error(e);
            }
        }

        Ok(())
    }

    /// Process pending async messages
    async fn process_messages(&mut self) {
        while let Ok(msg) = self.message_rx.try_recv() {
            match msg {
                ChatServiceMessage::TextChunk(text) => {
                    // Handle streaming text (not implemented yet)
                    let _ = text;
                }
                ChatServiceMessage::SkillCallStarted(call) => {
                    self.chat_panel.add_pending_skill_call(call);
                }
                ChatServiceMessage::SkillCallCompleted(call) => {
                    self.chat_panel.complete_skill_call(call);
                }
                ChatServiceMessage::Done => {
                    // Response complete
                }
                ChatServiceMessage::Error(e) => {
                    self.chat_panel.add_message(ChatMessage {
                        role: MessageRole::System,
                        content: format!("Error: {}", e),
                        skill_call: None,
                    });
                }
            }
        }
    }
}
