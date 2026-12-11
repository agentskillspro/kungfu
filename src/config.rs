//! Configuration for KungFu runtime

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::error::{Error, Result};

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
    /// Security-scan enforcement
    #[serde(default)]
    pub scan: ScanConfig,
    /// Audit log sink
    #[serde(default)]
    pub audit: AuditConfig,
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
            scan: ScanConfig::default(),
            audit: AuditConfig::default(),
        }
    }
}

/// Places a config file is looked for when `--config`/`KUNGFU_CONFIG` is not
/// given, in order. The first one that exists wins.
pub fn config_search_paths() -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from("kungfu.toml")];
    if let Some(dir) = dirs::config_dir() {
        paths.push(dir.join("kungfu").join("config.toml"));
    }
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join(".kungfu").join("config.toml"));
    }
    paths
}

/// Where `kungfu registry add` / `kungfu auth api-key` write when no config
/// file exists yet.
pub fn default_config_path() -> PathBuf {
    dirs::config_dir()
        .map(|d| d.join("kungfu").join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("kungfu.toml"))
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| Error::Config(format!("cannot read config {}: {}", path.display(), e)))?;
        let config: Config = toml::from_str(&content)
            .map_err(|e| Error::Config(format!("invalid config {}: {}", path.display(), e)))?;
        Ok(config)
    }

    /// Resolve and load the config file, then apply environment overrides.
    ///
    /// An explicit path (from `--config` or `KUNGFU_CONFIG`) must exist; the
    /// search paths are optional. Returns the path that was loaded, if any.
    pub fn load(explicit: Option<&Path>) -> Result<(Self, Option<PathBuf>)> {
        let (mut config, source) = match explicit {
            Some(path) => (Self::from_file(path)?, Some(path.to_path_buf())),
            None => match config_search_paths().into_iter().find(|p| p.is_file()) {
                Some(path) => (Self::from_file(&path)?, Some(path)),
                None => (Self::default(), None),
            },
        };
        config.apply_env()?;
        Ok((config, source))
    }

    /// Environment overrides for settings that have no CLI flag on every
    /// command. Serve flags read their own env vars through clap.
    fn apply_env(&mut self) -> Result<()> {
        if let Ok(value) = std::env::var("KUNGFU_SCAN_ENFORCE") {
            self.scan.enforce = value.parse()?;
        }
        if let Ok(path) = std::env::var("KUNGFU_AUDIT_FILE") {
            if !path.is_empty() {
                self.audit.sink = AuditSink::File;
                self.audit.path = Some(path);
            }
        }
        Ok(())
    }
}

/// Expand a leading `~` to the home directory.
pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(path));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Fix the data directory for this process: `--data-dir`/`KUNGFU_DATA_DIR`,
/// then `[server] data_dir`, then `~/.kungfu`.
pub fn init_data_dir(cli: Option<PathBuf>, config: &Config) -> PathBuf {
    let dir = cli
        .or_else(|| config.server.data_dir.as_deref().map(expand_tilde))
        .unwrap_or_else(|| expand_tilde("~/.kungfu"));
    DATA_DIR.get_or_init(|| dir).clone()
}

/// Directory holding kungfu's state (installed skills, indexes, scan/version
/// databases). Falls back to `~/.kungfu` if `init_data_dir` was never called.
pub fn data_dir() -> PathBuf {
    DATA_DIR.get_or_init(|| expand_tilde("~/.kungfu")).clone()
}

/// What to do when a security scan finds a Critical issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ScanEnforce {
    /// Don't scan automatically
    Off,
    /// Scan and report, but allow
    #[default]
    Warn,
    /// Refuse skills with Critical findings
    Block,
}

impl std::str::FromStr for ScanEnforce {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Ok(Self::Off),
            "warn" => Ok(Self::Warn),
            "block" => Ok(Self::Block),
            other => Err(Error::Config(format!(
                "invalid scan enforce mode '{}' (expected off, warn or block)",
                other
            ))),
        }
    }
}

/// `[scan]` section
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ScanConfig {
    pub enforce: ScanEnforce,
}

/// Where audit entries go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AuditSink {
    /// In-memory ring buffer only (visible via the API and web UI)
    #[default]
    Memory,
    /// Also append JSON lines to `path`
    File,
}

/// `[audit]` section
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AuditConfig {
    pub sink: AuditSink,
    pub path: Option<String>,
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
    /// Directory containing skills
    pub skills_dir: String,
    /// State directory (defaults to ~/.kungfu)
    pub data_dir: Option<String>,
    /// API key required in the X-API-Key header (prefer KUNGFU_API_KEY)
    pub api_key: Option<String>,
    /// Browser origins allowed to call the API (same-origin only when empty)
    pub cors_origins: Vec<String>,
    /// Expose Prometheus metrics at /metrics
    pub metrics: bool,
    /// Requests per second per client IP (unset = no limit)
    pub rate_limit: Option<u32>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8400,
            mode: "local".to_string(),
            tls_cert: None,
            tls_key: None,
            skills_dir: "./skills".to_string(),
            data_dir: None,
            api_key: None,
            cors_origins: Vec::new(),
            metrics: false,
            rate_limit: None,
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
    /// Network ceiling for WASM skills: "none" blocks all skill HTTP;
    /// "outbound" (default) lets skills that declare network access reach
    /// public addresses
    pub network_access: String,
    /// Maximum compiled module cache size
    pub cache_size: usize,
    /// Let WASM skills with a network capability reach private, loopback and
    /// link-local addresses (off by default: blocks SSRF to metadata endpoints)
    pub allow_private_network: bool,
    /// Host environment variables a WASM skill may read via `env_get`, if it
    /// also lists them in `capabilities.env_vars`. Empty = none.
    pub env_allowlist: Vec<String>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            engine: "wasmtime".to_string(),
            max_memory_mb: 128,
            max_fuel: 10_000_000,
            timeout_ms: 30_000,
            network_access: "outbound".to_string(),
            cache_size: 100,
            allow_private_network: false,
            env_allowlist: Vec::new(),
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
    /// The server's limits, tightened by whatever the skill declares (a
    /// skill can ask for less time or memory, never more).
    pub fn for_skill(config: &RuntimeConfig, skill: &crate::skill::LoadedSkill) -> Self {
        let mut limits = Self::from_config(config);
        if let Some(t) = skill.declared_limits.timeout_ms {
            limits.timeout_ms = limits.timeout_ms.min(t.max(1));
        }
        if let Some(m) = skill.declared_limits.max_memory_mb {
            limits.max_memory = limits.max_memory.min((m.max(1) as usize) * 1024 * 1024);
        }
        limits
    }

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
    #[default]
    Standard,
    /// GitHub-based tap (auto-discovers skills from repo)
    Github,
    /// skills.sh registry (https://skills.sh)
    #[serde(rename = "skills.sh")]
    SkillsSh,
    /// AgentSkillsPro API (https://api.agentskillspro.com, or a self-hosted
    /// copy): searched live, bundles signature- and checksum-verified
    #[serde(rename = "agentskillspro")]
    AgentSkillsPro,
}

impl std::str::FromStr for RegistryType {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, String> {
        match s {
            "standard" => Ok(Self::Standard),
            "github" => Ok(Self::Github),
            "skills.sh" => Ok(Self::SkillsSh),
            "agentskillspro" | "asp" => Ok(Self::AgentSkillsPro),
            other => Err(format!(
                "unknown registry type '{other}' (expected standard, github, skills.sh or agentskillspro)"
            )),
        }
    }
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
            // Point it somewhere with `KUNGFU_REGISTRY` (and
            // `KUNGFU_REGISTRY_TYPE=agentskillspro` for the AgentSkillsPro
            // marketplace), or a `[[registry]]` entry in the config — which is
            // how a self-hosted deployment is meant to be set up anyway.
            name: "local".to_string(),
            url: std::env::var("KUNGFU_REGISTRY").unwrap_or_default(),
            priority: 100,
            auth: RegistryAuthType::None,
            auth_key_name: None,
            enabled: std::env::var("KUNGFU_REGISTRY").is_ok(),
            registry_type: std::env::var("KUNGFU_REGISTRY_TYPE")
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or_default(),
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
            Some(PathBuf::from(path))
        }
    }
}

/// Edit the config file as raw TOML so keys the user never set are not
/// written out with their defaults. Returns the path that was written.
pub fn edit_config_file(
    loaded_from: Option<&Path>,
    edit: impl FnOnce(&mut toml::Table) -> Result<()>,
) -> Result<PathBuf> {
    let path = loaded_from
        .map(Path::to_path_buf)
        .unwrap_or_else(default_config_path);
    let mut table: toml::Table = if path.is_file() {
        std::fs::read_to_string(&path)?
            .parse()
            .map_err(|e| Error::Config(format!("invalid config {}: {}", path.display(), e)))?
    } else {
        toml::Table::new()
    };
    edit(&mut table)?;
    // Round-trip through Config so a bad edit can't leave an unloadable file.
    let text = toml::to_string_pretty(&table)
        .map_err(|e| Error::Config(format!("cannot serialise config: {}", e)))?;
    toml::from_str::<Config>(&text)
        .map_err(|e| Error::Config(format!("edit would produce an invalid config: {}", e)))?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // The file may now hold tokens.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(path)
}

pub fn registry_array(table: &mut toml::Table) -> Result<&mut Vec<toml::Value>> {
    table
        .entry("registry")
        .or_insert_with(|| toml::Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| {
            Error::Config("`registry` in the config file must be an array of tables".into())
        })
}
