//! Configuration for KungFu runtime

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::error::Result;

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub server: ServerConfig,
    pub runtime: RuntimeConfig,
    pub policy: PolicyConfig,
    /// Registry configurations (multiple registries supported)
    #[serde(default)]
    pub registry: Vec<RegistryConfig>,
    /// Authentication configuration
    #[serde(default)]
    pub auth: AuthConfig,
    /// Agent directory configurations for skill discovery
    #[serde(default = "AgentConfig::defaults")]
    pub agents: Vec<AgentConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            runtime: RuntimeConfig::default(),
            policy: PolicyConfig::default(),
            registry: vec![RegistryConfig::default()],
            auth: AuthConfig::default(),
            agents: AgentConfig::defaults(),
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

/// Registry authentication type
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RegistryAuthType {
    /// No authentication required
    #[default]
    None,
    /// GitHub token authentication (uses GITHUB_TOKEN env var or config)
    Github,
    /// Custom API key authentication
    #[serde(rename = "api-key")]
    ApiKey,
}

/// Registry type for tap system
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RegistryType {
    /// Standard registry with pre-built index.db
    Standard,
    /// GitHub-based tap (auto-discovers skills from repo)
    Github,
    /// skills.sh registry (https://skills.sh)
    #[default]
    #[serde(rename = "skills.sh")]
    SkillsSh,
}

fn default_priority() -> u32 {
    100
}

fn default_enabled() -> bool {
    true
}

fn default_branch() -> String {
    "main".to_string()
}

/// Single registry configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryConfig {
    /// Unique registry name
    pub name: String,
    /// Base URL for the registry
    /// For GitHub: https://raw.githubusercontent.com/{owner}/{repo}/{branch}
    pub url: String,
    /// Priority (higher = checked first)
    #[serde(default = "default_priority")]
    pub priority: u32,
    /// Authentication type
    #[serde(default)]
    pub auth: RegistryAuthType,
    /// Name of the API key in auth.api_keys (if auth = "api-key")
    #[serde(default)]
    pub auth_key_name: Option<String>,
    /// Whether this registry is enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Registry type: standard (pre-built index) or github (tap)
    #[serde(default)]
    pub registry_type: RegistryType,
    /// GitHub owner/repo (e.g., "myorg/skills") - only for github type
    #[serde(default)]
    pub github_repo: Option<String>,
    /// Git branch to use (default: "main")
    #[serde(default = "default_branch")]
    pub branch: String,
    /// Last sync timestamp (ISO 8601)
    #[serde(default)]
    pub last_sync: Option<String>,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        Self {
            // No remote registry by default.
            //
            // This used to default to `https://skills.sh` with `enabled: true`,
            // so a fresh install searched and installed from a third-party
            // catalogue we do not operate — and sent every user's queries there.
            // For a tool whose whole positioning is "runs behind your firewall",
            // that was the wrong default twice over.
            //
            // It is off rather than repointed at api.claudeskillspro.com because
            // the ClaudeSkillPro API speaks a different protocol
            // (`/v1/marketplace/search`, not `/api/search`) and `RegistryType`
            // has no variant for it yet. Enabling a URL we cannot actually talk
            // to would trade a wrong answer for a 404.
            //
            // Point it somewhere real with `KUNGFU_REGISTRY`, or a `[[registry]]`
            // entry in the config — which is how a self-hosted deployment is
            // meant to be set up anyway. For the public marketplace, use the
            // `claudeskillspro` CLI.
            name: "local".to_string(),
            url: std::env::var("KUNGFU_REGISTRY").unwrap_or_default(),
            priority: 100,
            auth: RegistryAuthType::None,
            auth_key_name: None,
            enabled: std::env::var("KUNGFU_REGISTRY").is_ok(),
            registry_type: RegistryType::Standard,
            github_repo: None,
            branch: "main".to_string(),
            last_sync: None,
        }
    }
}

/// Authentication configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthConfig {
    /// GitHub token (or use GITHUB_TOKEN env var)
    #[serde(default)]
    pub github_token: Option<String>,
    /// Custom API keys by name
    #[serde(default)]
    pub api_keys: HashMap<String, String>,
}

/// Agent type for skill directories
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AgentType {
    /// Universal mode - works with all agents (.agent/skills)
    #[default]
    Universal,
    /// Claude Code specific (.claude/skills)
    Claude,
    /// KungFu package manager (~/.kungfu/skills)
    Kungfu,
    /// Custom user-defined directory
    Custom,
}

/// Agent scope - project-level or global
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AgentScope {
    /// Project-local skills directory
    #[default]
    Project,
    /// Global (user home) skills directory
    Global,
}

/// Agent installation configuration for skill discovery
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// Unique agent name (e.g., "project-universal", "global-claude")
    pub name: String,
    /// Agent type for display/icon
    #[serde(default)]
    pub agent_type: AgentType,
    /// Path to skills directory (supports ~ expansion)
    pub skills_dir: String,
    /// Scope: project or global
    #[serde(default)]
    pub scope: AgentScope,
    /// Whether this agent directory is enabled for scanning
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Priority (higher = checked first for skill resolution)
    #[serde(default = "default_agent_priority")]
    pub priority: u32,
}

fn default_agent_priority() -> u32 {
    50
}

impl AgentConfig {
    /// Create default agent configurations for auto-detection
    pub fn defaults() -> Vec<Self> {
        vec![
            // Priority 1: Project universal (./.agent/skills)
            AgentConfig {
                name: "project-universal".to_string(),
                agent_type: AgentType::Universal,
                skills_dir: "./.agent/skills".to_string(),
                scope: AgentScope::Project,
                enabled: true,
                priority: 100,
            },
            // Priority 2: Global universal (~/.agent/skills)
            AgentConfig {
                name: "global-universal".to_string(),
                agent_type: AgentType::Universal,
                skills_dir: "~/.agent/skills".to_string(),
                scope: AgentScope::Global,
                enabled: true,
                priority: 90,
            },
            // Priority 3: Project Claude (./.claude/skills)
            AgentConfig {
                name: "project-claude".to_string(),
                agent_type: AgentType::Claude,
                skills_dir: "./.claude/skills".to_string(),
                scope: AgentScope::Project,
                enabled: true,
                priority: 80,
            },
            // Priority 4: Global Claude (~/.claude/skills)
            AgentConfig {
                name: "global-claude".to_string(),
                agent_type: AgentType::Claude,
                skills_dir: "~/.claude/skills".to_string(),
                scope: AgentScope::Global,
                enabled: true,
                priority: 70,
            },
            // Priority 5: KungFu package manager (~/.kungfu/skills)
            AgentConfig {
                name: "kungfu".to_string(),
                agent_type: AgentType::Kungfu,
                skills_dir: "~/.kungfu/skills".to_string(),
                scope: AgentScope::Global,
                enabled: true,
                priority: 60,
            },
        ]
    }

    /// Expand ~ in path to home directory
    #[allow(dead_code)] // used by deferred agent-scope path resolution
    pub fn expanded_path(&self) -> Option<std::path::PathBuf> {
        let path = &self.skills_dir;
        if path.starts_with("~/") {
            dirs::home_dir().map(|home| home.join(&path[2..]))
        } else if path.starts_with("~") {
            dirs::home_dir()
        } else {
            Some(std::path::PathBuf::from(path))
        }
    }
}
