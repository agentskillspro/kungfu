//! TUI services for LLM and skill execution

pub mod chat_service;
pub mod mock_provider;

pub use chat_service::{
    ChatMessage, ChatResponse, ChatService, MessageRole, SkillCall, SkillCallStatus,
};
pub use mock_provider::MockLlmProvider;

/// Trait for LLM providers
#[async_trait::async_trait]
pub trait LlmProvider: Send + Sync {
    /// Generate a response to a message
    /// `skills` holds the loaded skills as "name<TAB>description".
    async fn generate(&self, messages: &[ChatMessage], skills: &[String]) -> ChatResponse;

    /// Check if this is a mock provider
    #[allow(dead_code)] // distinguishes mock vs real provider (deferred)
    fn is_mock(&self) -> bool;
}
