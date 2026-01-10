//! Skill executor component for executing skills with JSON input

use crate::skill::SkillMetadata;
use crate::tui::theme::Theme;

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};
use tui_textarea::TextArea;

/// Skill executor state
pub struct SkillExecutor {
    /// Currently selected skill
    pub current_skill: Option<SkillMetadata>,
    /// JSON input text area
    pub input: TextArea<'static>,
    /// Execution result
    pub result: Option<ExecutionResult>,
    /// Whether execution is in progress
    pub loading: bool,
}

/// Result of skill execution
#[derive(Debug, Clone)]
pub enum ExecutionResult {
    Success(serde_json::Value),
    Error(String),
}

impl SkillExecutor {
    pub fn new() -> Self {
        let mut input = TextArea::default();
        input.set_cursor_line_style(Style::default());
        input.set_placeholder_text("Enter JSON input here...");

        // Set default input
        input.insert_str("{}");

        Self {
            current_skill: None,
            input,
            result: None,
            loading: false,
        }
    }

    /// Set the current skill to execute
    pub fn set_skill(&mut self, skill: SkillMetadata) {
        // Generate example input from schema
        let example_input = generate_example_input(&skill.input_schema);

        // Clear and set new input
        self.input.select_all();
        self.input.cut();
        self.input.insert_str(&example_input);

        self.current_skill = Some(skill);
        self.result = None;
    }

    /// Set the execution result
    pub fn set_result(&mut self, output: serde_json::Value) {
        self.result = Some(ExecutionResult::Success(output));
        self.loading = false;
    }

    /// Set an error result
    pub fn set_error(&mut self, error: String) {
        self.result = Some(ExecutionResult::Error(error));
        self.loading = false;
    }

    /// Set loading state
    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
        if loading {
            self.result = None;
        }
    }

    /// Render the skill executor
    pub fn render(&mut self, frame: &mut Frame, area: Rect, focused: bool) {
        let Some(ref skill) = self.current_skill else {
            return;
        };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),  // Skill name
                Constraint::Length(8),  // Input area
                Constraint::Min(5),     // Output area
            ])
            .split(area);

        // Skill header
        let header_block = Block::default()
            .borders(Borders::ALL)
            .border_style(if focused { Theme::border_focused() } else { Theme::border() })
            .title(" Execute Skill ");

        let header_text = vec![
            Line::from(vec![
                Span::styled(&skill.name, Theme::highlight().add_modifier(Modifier::BOLD)),
                Span::styled(format!(" v{}", skill.version), Theme::muted()),
            ]),
        ];

        let header = Paragraph::new(header_text).block(header_block);
        frame.render_widget(header, chunks[0]);

        // Input area
        let input_block = Block::default()
            .borders(Borders::ALL)
            .border_style(if focused { Theme::border_focused() } else { Theme::border() })
            .title(" JSON Input (Enter to execute) ");

        self.input.set_block(input_block);
        frame.render_widget(&self.input, chunks[1]);

        // Output area
        let output_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Theme::border())
            .title(" Output ");

        let output_content = if self.loading {
            vec![
                Line::from(""),
                Line::from(Span::styled("  ⏳ Executing...", Theme::warning())),
            ]
        } else {
            match &self.result {
                Some(ExecutionResult::Success(value)) => {
                    let json_str = serde_json::to_string_pretty(value)
                        .unwrap_or_else(|_| value.to_string());

                    let mut lines = vec![Line::from("")];
                    for line in json_str.lines() {
                        lines.push(Line::from(Span::styled(
                            format!("  {}", line),
                            Theme::success(),
                        )));
                    }
                    lines
                }
                Some(ExecutionResult::Error(err)) => {
                    vec![
                        Line::from(""),
                        Line::from(Span::styled(
                            format!("  Error: {}", err),
                            Theme::error(),
                        )),
                    ]
                }
                None => {
                    vec![
                        Line::from(""),
                        Line::from(Span::styled(
                            "  Press Enter to execute skill",
                            Theme::muted(),
                        )),
                    ]
                }
            }
        };

        let output = Paragraph::new(output_content)
            .block(output_block)
            .wrap(Wrap { trim: false });

        frame.render_widget(output, chunks[2]);
    }
}

impl Default for SkillExecutor {
    fn default() -> Self {
        Self::new()
    }
}

/// Generate example input from JSON schema
fn generate_example_input(schema: &serde_json::Value) -> String {
    if schema.is_null() {
        return "{}".to_string();
    }

    let mut example = serde_json::Map::new();

    if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
        for (key, prop_schema) in properties {
            let value = match prop_schema.get("type").and_then(|t| t.as_str()) {
                Some("string") => {
                    let desc = prop_schema
                        .get("description")
                        .and_then(|d| d.as_str())
                        .unwrap_or("example");
                    serde_json::Value::String(desc.to_string())
                }
                Some("number") | Some("integer") => serde_json::Value::Number(42.into()),
                Some("boolean") => serde_json::Value::Bool(true),
                Some("array") => serde_json::Value::Array(vec![]),
                Some("object") => serde_json::Value::Object(serde_json::Map::new()),
                _ => serde_json::Value::Null,
            };
            example.insert(key.clone(), value);
        }
    }

    serde_json::to_string_pretty(&serde_json::Value::Object(example))
        .unwrap_or_else(|_| "{}".to_string())
}
