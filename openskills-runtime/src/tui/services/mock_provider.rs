//! Mock LLM provider for demos without API key

use super::{ChatMessage, ChatResponse, LlmProvider, MessageRole, SkillCall, SkillCallStatus};

/// Mock LLM provider that simulates responses
pub struct MockLlmProvider {
    /// Response templates
    responses: Vec<MockResponse>,
}

struct MockResponse {
    triggers: Vec<&'static str>,
    response: &'static str,
    skill_call: Option<(&'static str, &'static str)>, // (skill_name, args_json)
}

impl MockLlmProvider {
    pub fn new() -> Self {
        Self {
            responses: vec![
                MockResponse {
                    triggers: vec!["echo", "test", "hello"],
                    response: "I'll use the echo skill to demonstrate.",
                    skill_call: Some(("demo-echo", r#"{"message": "Hello from OpenSkills!"}"#)),
                },
                MockResponse {
                    triggers: vec!["weather", "temperature", "forecast"],
                    response: "Let me check the weather for you using the weather skill.",
                    skill_call: Some(("weather-lookup", r#"{"city": "San Francisco"}"#)),
                },
                MockResponse {
                    triggers: vec!["calculate", "math", "compute", "add", "multiply"],
                    response: "I'll calculate that for you.",
                    skill_call: Some(("calculator", r#"{"expression": "2 + 2 * 10"}"#)),
                },
                MockResponse {
                    triggers: vec!["skill", "list", "available", "what can"],
                    response: "Here are the available skills:\n\n\
                        - **demo-echo**: Echoes back the input message\n\
                        - **echo-wasm**: WASM-based echo skill\n\
                        - **logger-demo**: Demonstrates logging capabilities\n\n\
                        Try asking me to use one of these skills!",
                    skill_call: None,
                },
                MockResponse {
                    triggers: vec!["help", "how", "what"],
                    response: "I'm the OpenSkills TUI demo running in **mock mode**.\n\n\
                        You can:\n\
                        - Ask me to 'echo something' to see skill invocation\n\
                        - Ask about the 'weather' to see another skill\n\
                        - Ask me to 'calculate' a math expression\n\
                        - Switch to the Skills tab (press 2) to browse and execute skills directly\n\n\
                        This demo shows how skills are automatically invoked during conversation!",
                    skill_call: None,
                },
            ],
        }
    }

    fn find_response(&self, message: &str) -> Option<&MockResponse> {
        let lower = message.to_lowercase();

        for response in &self.responses {
            for trigger in &response.triggers {
                if lower.contains(trigger) {
                    return Some(response);
                }
            }
        }

        None
    }

    fn default_response() -> &'static str {
        "I'm the OpenSkills demo in mock mode. Try asking me to:\n\
            - 'Echo hello world'\n\
            - 'What skills are available?'\n\
            - 'Calculate 2 + 2'\n\n\
            Press '2' to switch to the Skills tab and explore available skills!"
    }
}

impl Default for MockLlmProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LlmProvider for MockLlmProvider {
    async fn generate(&self, messages: &[ChatMessage], _skills: &[String]) -> ChatResponse {
        // Get the last user message
        let last_user_message = messages
            .iter()
            .rev()
            .find(|m| m.role == MessageRole::User)
            .map(|m| m.content.as_str())
            .unwrap_or("");

        if let Some(mock_response) = self.find_response(last_user_message) {
            let skill_call = mock_response.skill_call.map(|(name, args)| {
                SkillCall {
                    skill_name: name.to_string(),
                    arguments: serde_json::from_str(args).unwrap_or(serde_json::Value::Null),
                    result: None,
                    duration_ms: None,
                    status: SkillCallStatus::Pending,
                }
            });

            ChatResponse {
                content: mock_response.response.to_string(),
                skill_call,
            }
        } else {
            ChatResponse {
                content: Self::default_response().to_string(),
                skill_call: None,
            }
        }
    }

    fn is_mock(&self) -> bool {
        true
    }
}
