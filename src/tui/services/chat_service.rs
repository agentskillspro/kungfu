//! Chat service for managing conversations with LLM

use std::sync::Arc;

use super::LlmProvider;
use crate::config::ResourceLimits;
use crate::registry::SkillRegistry;
use crate::runtime::WasmRuntime;

/// Message role
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

/// A skill call event
#[derive(Debug, Clone)]
pub struct SkillCall {
    pub skill_name: String,
    pub arguments: serde_json::Value,
    pub result: Option<serde_json::Value>,
    pub duration_ms: Option<u64>,
    pub status: SkillCallStatus,
}

/// Status of a skill call
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillCallStatus {
    Pending,
    Running,
    Completed,
    Error,
}

/// A chat message
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: MessageRole,
    pub content: String,
    pub skill_call: Option<SkillCall>,
}

/// Response from the chat service
#[derive(Debug, Clone)]
pub struct ChatResponse {
    pub content: String,
    pub skill_call: Option<SkillCall>,
}

/// Chat service for managing conversations
pub struct ChatService {
    provider: Box<dyn LlmProvider>,
    registry: Arc<SkillRegistry>,
    messages: Vec<ChatMessage>,
    wasm_runtime: Option<WasmRuntime>,
}

impl ChatService {
    /// Create a new chat service
    pub fn new(provider: Box<dyn LlmProvider>, registry: Arc<SkillRegistry>) -> Self {
        // Try to create WASM runtime for skill execution
        let wasm_runtime = WasmRuntime::new(&crate::config::RuntimeConfig::default()).ok();

        Self {
            provider,
            registry,
            messages: Vec::new(),
            wasm_runtime,
        }
    }

    /// Send a message and get a response
    pub async fn send_message(&mut self, content: &str) -> ChatResponse {
        // Add user message to history
        self.messages.push(ChatMessage {
            role: MessageRole::User,
            content: content.to_string(),
            skill_call: None,
        });

        // Available skills as "name<TAB>description"
        let skills: Vec<String> = self
            .registry
            .list()
            .iter()
            .map(|s| format!("{}\t{}", s.name, s.description))
            .collect();

        // Generate response
        let response = self.provider.generate(&self.messages, &skills).await;

        // If there's a skill call, execute it
        let final_response = if let Some(ref call) = response.skill_call {
            if call.status == SkillCallStatus::Pending {
                // Execute the skill
                let result = self
                    .execute_skill_internal(&call.skill_name, call.arguments.clone())
                    .await;

                let completed_call = SkillCall {
                    skill_name: call.skill_name.clone(),
                    arguments: call.arguments.clone(),
                    result: result.as_ref().ok().cloned(),
                    duration_ms: Some(0), // TODO: track actual duration
                    status: if result.is_ok() {
                        SkillCallStatus::Completed
                    } else {
                        SkillCallStatus::Error
                    },
                };

                // Format response with skill result
                let result_text = match &result {
                    Ok(output) => {
                        serde_json::to_string_pretty(output).unwrap_or_else(|_| output.to_string())
                    }
                    Err(e) => format!("Error: {}", e),
                };

                ChatResponse {
                    content: format!(
                        "{}\n\nSkill result:\n```json\n{}\n```",
                        response.content, result_text
                    ),
                    skill_call: Some(completed_call),
                }
            } else {
                response
            }
        } else {
            response
        };

        // Add assistant message to history
        self.messages.push(ChatMessage {
            role: MessageRole::Assistant,
            content: final_response.content.clone(),
            skill_call: final_response.skill_call.clone(),
        });

        final_response
    }

    /// Execute a skill by name
    pub async fn execute_skill(
        &self,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        self.execute_skill_internal(name, arguments).await
    }

    /// Internal skill execution
    async fn execute_skill_internal(
        &self,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        // Get the skill from registry
        let skill = self
            .registry
            .get(name)
            .ok_or_else(|| format!("Skill '{}' not found", name))?;

        // Check if skill has WASM
        if skill.wasm_bytes.is_none() {
            return Err(format!("Skill '{}' has no WASM module", name));
        }

        // Get WASM runtime
        let runtime = self
            .wasm_runtime
            .as_ref()
            .ok_or_else(|| "WASM runtime not available".to_string())?;

        // Create resource limits
        let limits = ResourceLimits::default();

        // Execute
        let result = runtime
            .execute(&skill, arguments, limits)
            .await
            .map_err(|e| format!("Execution failed: {}", e))?;

        if result.status == "ok" {
            result.output.ok_or_else(|| "No output".to_string())
        } else {
            Err(result.error.unwrap_or_else(|| "Unknown error".to_string()))
        }
    }

    /// Clear conversation history
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.messages.clear();
    }
}
