//! TUI module for KungFu interactive demo
//!
//! Provides a terminal user interface for:
//! - Interactive chat with LLM + automatic skill invocation
//! - Skill browsing, searching, and execution
//! - Mock mode for demos without API keys

pub mod app;
pub mod components;
pub mod events;
pub mod services;
pub mod theme;
pub mod ui;

pub use app::App;

use crate::error::Result;
use std::path::PathBuf;

/// TUI configuration
#[derive(Debug, Clone)]
// Config fields consumed once the real LLM provider is wired (deferred).
#[allow(dead_code)]
pub struct TuiConfig {
    /// Skills directory
    pub skills_dir: PathBuf,
    /// Run in mock mode (no API key required)
    pub mock_mode: bool,
    /// OpenAI API base URL
    pub api_base_url: Option<String>,
    /// Model to use
    pub model: String,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            skills_dir: PathBuf::from("./skills"),
            mock_mode: false,
            api_base_url: None,
            model: "gpt-4o-mini".to_string(),
        }
    }
}

/// Run the TUI application
pub async fn run(config: TuiConfig) -> Result<()> {
    let mut app = App::new(config)?;
    app.run().await
}
