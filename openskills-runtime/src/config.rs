//! Configuration for OpenSkills runtime

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::Result;

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerConfig,
    pub runtime: RuntimeConfig,
    pub policy: PolicyConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            runtime: RuntimeConfig::default(),
            policy: PolicyConfig::default(),
        }
    }
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }
}

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// Host to bind to
    pub host: String,
    /// Port to listen on
    pub port: u16,
    /// Server mode: "local" or "remote"
    pub mode: String,
    /// TLS certificate path (for remote mode)
    pub tls_cert: Option<String>,
    /// TLS key path (for remote mode)
    pub tls_key: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8400,
            mode: "local".to_string(),
            tls_cert: None,
            tls_key: None,
        }
    }
}

/// WASM runtime configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeConfig {
    /// WASM engine to use
    pub engine: String,
    /// Maximum memory per skill in MB
    pub max_memory_mb: u32,
    /// Maximum fuel (CPU instructions) per skill
    pub max_fuel: u64,
    /// Default timeout in milliseconds
    pub timeout_ms: u64,
    /// Network access policy: "none", "outbound", or "full"
    pub network_access: String,
    /// Maximum compiled module cache size
    pub cache_size: usize,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            engine: "wasmtime".to_string(),
            max_memory_mb: 128,
            max_fuel: 10_000_000,
            timeout_ms: 30_000,
            network_access: "none".to_string(),
            cache_size: 100,
        }
    }
}

/// Policy configuration for skill filtering and auditing
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PolicyConfig {
    /// Allow all skills (no filtering)
    pub allow_all: bool,
    /// List of allowed skill names (if allow_all is false)
    pub allowed_skills: Vec<String>,
    /// List of denied skill names
    pub denied_skills: Vec<String>,
    /// Path to audit log file
    pub audit_log: Option<String>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            allow_all: true,
            allowed_skills: Vec::new(),
            denied_skills: Vec::new(),
            audit_log: None,
        }
    }
}

/// Resource limits for skill execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    /// Maximum memory in bytes
    pub max_memory: usize,
    /// Maximum fuel (CPU budget)
    pub max_fuel: u64,
    /// Timeout in milliseconds
    pub timeout_ms: u64,
    /// Maximum output size in bytes
    pub max_output_bytes: usize,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_memory: 128 * 1024 * 1024, // 128 MB
            max_fuel: 10_000_000,
            timeout_ms: 30_000,
            max_output_bytes: 1_024_000, // 1 MB
        }
    }
}

impl ResourceLimits {
    pub fn from_config(config: &RuntimeConfig) -> Self {
        Self {
            max_memory: (config.max_memory_mb as usize) * 1024 * 1024,
            max_fuel: config.max_fuel,
            timeout_ms: config.timeout_ms,
            ..Default::default()
        }
    }
}
