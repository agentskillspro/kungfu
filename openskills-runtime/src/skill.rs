//! Skill types and manifest handling
//!
//! Fully compatible with Claude Skills format (SKILL.md with YAML frontmatter).
//!
//! **Execution modes:**
//! - `script` - Native bash/python execution (Claude Skills standard)
//! - `wasm` - Sandboxed WebAssembly (OpenSkills extension for secure execution)
//!
//! **Directory structure (Claude Skills compatible):**
//! ```text
//! skill-name/
//! ├── SKILL.md           # Required: YAML frontmatter + instructions
//! ├── REFERENCE.md       # Optional: Reference docs
//! ├── scripts/           # Optional: Scripts (Claude Skills standard)
//! │   ├── main.py
//! │   └── helper.sh
//! └── skill.wasm         # Optional: WASM module (OpenSkills extension)
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

use crate::error::{Error, Result};

/// Detected runtime type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeType {
    Script,  // Claude Skills native
    Wasm,    // OpenSkills sandboxed
    None,    // Instructions only
}

/// Script information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptInfo {
    pub path: String,
    pub script_type: ScriptType,
    pub dependencies: Vec<String>,
}

/// Script type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptType {
    Python,
    Bash,
}

/// Parse YAML frontmatter from a SKILL.md file
///
/// Claude Skills format: YAML between `---` delimiters at the start of the file
/// ```markdown
/// ---
/// name: my-skill
/// description: What it does
/// ---
/// # My Skill
/// Instructions...
/// ```
pub fn parse_frontmatter(content: &str) -> Result<(SkillManifest, String)> {
    let content = content.trim_start();

    // Must start with ---
    if !content.starts_with("---") {
        return Err(Error::InvalidManifest(
            "SKILL.md must start with YAML frontmatter (---)".to_string()
        ));
    }

    // Find the closing ---
    let after_first = &content[3..];
    let end_pos = after_first.find("\n---")
        .ok_or_else(|| Error::InvalidManifest(
            "SKILL.md frontmatter must have closing ---".to_string()
        ))?;

    let yaml_content = &after_first[..end_pos].trim();
    let markdown_content = after_first[end_pos + 4..].trim().to_string();

    // Parse YAML frontmatter
    let manifest: SkillManifest = serde_yaml::from_str(yaml_content)
        .map_err(|e| Error::InvalidManifest(format!("Invalid YAML frontmatter: {}", e)))?;

    manifest.validate()?;

    Ok((manifest, markdown_content))
}

/// Skill manifest parsed from SKILL.md YAML frontmatter
///
/// Compatible with Claude Skills format with OpenSkills runtime extensions.
/// See: https://docs.anthropic.com/en/docs/agents-and-tools/claude-code/skills
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillManifest {
    // === Claude Skills Standard Fields ===

    /// Skill name: lowercase, hyphens, max 64 chars
    pub name: String,

    /// Description: max 1024 chars, should include trigger terms for discovery
    pub description: String,

    // === OpenSkills Runtime Extensions ===

    /// Runtime configuration (OpenSkills extension)
    #[serde(default)]
    pub runtime: RuntimeSpec,

    /// Capability requirements (OpenSkills extension)
    #[serde(default)]
    pub capabilities: Capabilities,

    /// JSON Schema for skill input validation
    #[serde(default)]
    pub input_schema: serde_json::Value,

    /// JSON Schema for skill output (optional)
    #[serde(default)]
    pub output_schema: Option<serde_json::Value>,

    /// Skill dependencies (future use)
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

/// A skill dependency
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    /// Name of the required skill
    pub name: String,

    /// Version constraint (semver): "^1.0", "~1.2", ">=1.0 <2.0", "*"
    #[serde(default = "default_version_constraint")]
    pub version: String,

    /// Whether this dependency is optional
    #[serde(default)]
    pub optional: bool,
}

fn default_version_constraint() -> String {
    "*".to_string()
}

/// Runtime specification for a skill (OpenSkills extension)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSpec {
    /// Runtime type: "wasm" (script support planned for future)
    #[serde(rename = "type", default = "default_runtime_type")]
    pub runtime_type: String,

    /// Main WASM module path (default: skill.wasm)
    #[serde(default = "default_module")]
    pub module: String,

    /// Additional WASM modules (e.g., in scripts/ directory)
    #[serde(default)]
    pub modules: Vec<String>,

    /// Timeout in milliseconds
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,

    /// Maximum memory in MB
    #[serde(default = "default_max_memory")]
    pub max_memory_mb: u32,
}

impl Default for RuntimeSpec {
    fn default() -> Self {
        Self {
            runtime_type: default_runtime_type(),
            module: default_module(),
            modules: Vec::new(),
            timeout_ms: default_timeout(),
            max_memory_mb: default_max_memory(),
        }
    }
}

fn default_module() -> String {
    "skill.wasm".to_string()
}

fn default_runtime_type() -> String {
    "wasm".to_string()
}

fn default_timeout() -> u64 {
    30_000
}

fn default_max_memory() -> u32 {
    128
}

/// Capability requirements for a skill
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Capabilities {
    /// Network access: "none", "outbound", "full"
    #[serde(default)]
    pub network: String,

    /// Filesystem paths (read-only)
    #[serde(default)]
    pub filesystem: Vec<String>,

    /// Environment variables allowed
    #[serde(default)]
    pub env_vars: Vec<String>,

    /// HTTP client allowed
    #[serde(default)]
    pub http: bool,
}

impl SkillManifest {
    /// Load manifest from SKILL.md file
    pub fn from_skill_md(path: &Path) -> Result<(Self, String)> {
        let content = std::fs::read_to_string(path)?;
        parse_frontmatter(&content)
    }

    /// Get list of environment variable names allowed for this skill
    pub fn env_vars(&self) -> &[String] {
        &self.capabilities.env_vars
    }

    /// Validate the manifest (Claude Skills format rules)
    pub fn validate(&self) -> Result<()> {
        // Validate name format (Claude Skills: lowercase, hyphens, max 64 chars)
        if self.name.is_empty() {
            return Err(Error::InvalidManifest("name cannot be empty".to_string()));
        }

        if self.name.len() > 64 {
            return Err(Error::InvalidManifest(
                "name must be at most 64 characters".to_string(),
            ));
        }

        if !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(Error::InvalidManifest(
                "name must contain only lowercase letters, numbers, and hyphens".to_string(),
            ));
        }

        // Validate description (Claude Skills: max 1024 chars, non-empty)
        if self.description.is_empty() {
            return Err(Error::InvalidManifest("description cannot be empty".to_string()));
        }

        if self.description.len() > 1024 {
            return Err(Error::InvalidManifest(
                "description must be at most 1024 characters".to_string(),
            ));
        }

        Ok(())
    }

    /// Convert to API metadata format
    pub fn to_metadata(&self) -> SkillMetadata {
        SkillMetadata {
            name: self.name.clone(),
            description: self.description.clone(),
            version: "1.0.0".to_string(),
            input_schema: self.input_schema.clone(),
            output_schema: self.output_schema.clone(),
        }
    }
}

/// Skill metadata for API responses (Level 1)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMetadata {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
    pub input_schema: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<serde_json::Value>,
}

/// Loaded skill with all assets
#[derive(Debug, Clone)]
pub struct LoadedSkill {
    /// Skill manifest (parsed from SKILL.md frontmatter)
    pub manifest: SkillManifest,

    /// Path to skill directory
    pub path: std::path::PathBuf,

    /// Detected runtime type
    pub runtime_type: RuntimeType,

    /// Main WASM module bytes (if wasm runtime)
    pub wasm_bytes: Option<Vec<u8>>,

    /// Discovered scripts (if script runtime)
    pub scripts: Vec<ScriptInfo>,

    /// All detected dependencies (for user display)
    pub all_dependencies: Vec<String>,

    /// Markdown instructions (content after frontmatter)
    pub instructions: String,
}

impl LoadedSkill {
    /// Load a skill from a directory containing SKILL.md
    ///
    /// Auto-detects runtime type:
    /// 1. If scripts/ directory exists with .py/.sh files -> Script runtime (Claude Skills native)
    /// 2. If skill.wasm exists -> WASM runtime (OpenSkills sandboxed)
    /// 3. Otherwise -> Instructions only
    pub fn from_dir(path: &Path) -> Result<Self> {
        let skill_md_path = path.join("SKILL.md");

        if !skill_md_path.exists() {
            return Err(Error::InvalidManifest(format!(
                "SKILL.md not found in {}",
                path.display()
            )));
        }

        // Parse SKILL.md frontmatter
        let (manifest, instructions) = SkillManifest::from_skill_md(&skill_md_path)?;

        // Scan for scripts (Claude Skills native)
        let scripts_dir = path.join("scripts");
        let mut scripts = Vec::new();
        let mut all_dependencies = Vec::new();

        if scripts_dir.exists() && scripts_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&scripts_dir) {
                for entry in entries.flatten() {
                    let script_path = entry.path();
                    if script_path.is_file() {
                        if let Some(ext) = script_path.extension() {
                            let script_type = match ext.to_str() {
                                Some("py") => Some(ScriptType::Python),
                                Some("sh") | Some("bash") => Some(ScriptType::Bash),
                                _ => None,
                            };

                            if let Some(stype) = script_type {
                                let rel_path = format!("scripts/{}", entry.file_name().to_string_lossy());
                                let deps = detect_dependencies(&script_path, &stype);
                                all_dependencies.extend(deps.clone());
                                scripts.push(ScriptInfo {
                                    path: rel_path,
                                    script_type: stype,
                                    dependencies: deps,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Remove duplicates from dependencies
        all_dependencies.sort();
        all_dependencies.dedup();

        // Check for WASM module (OpenSkills extension)
        let wasm_path = path.join(&manifest.runtime.module);
        let wasm_bytes = if wasm_path.exists() && wasm_path.is_file() {
            Some(std::fs::read(&wasm_path)?)
        } else {
            None
        };

        // Determine runtime type (scripts take priority for Claude Skills compatibility)
        let runtime_type = if !scripts.is_empty() {
            RuntimeType::Script
        } else if wasm_bytes.is_some() {
            RuntimeType::Wasm
        } else {
            RuntimeType::None
        };

        Ok(Self {
            manifest,
            path: path.to_path_buf(),
            runtime_type,
            wasm_bytes,
            scripts,
            all_dependencies,
            instructions,
        })
    }

    /// Get content from the skill (Level 2/3)
    pub fn get_content(&self, content_path: &str) -> Result<String> {
        let full_path = self.path.join(content_path);

        if !full_path.starts_with(&self.path) {
            return Err(Error::Validation("Path traversal not allowed".to_string()));
        }

        if full_path.exists() {
            Ok(std::fs::read_to_string(&full_path)?)
        } else {
            Err(Error::SkillNotFound(format!(
                "Content not found: {}",
                content_path
            )))
        }
    }
}

/// Skill execution request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteRequest {
    pub skill_name: String,
    pub arguments: serde_json::Value,
    #[serde(default)]
    pub session: Option<SessionContext>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default)]
    pub resource_limits: Option<RequestResourceLimits>,
}

/// Session context for tracing
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionContext {
    pub conversation_id: Option<String>,
    pub user_id: Option<String>,
    pub trace_id: Option<String>,
}

/// Resource limits in request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestResourceLimits {
    pub max_memory_mb: Option<u32>,
    pub max_fuel: Option<u64>,
}

/// Skill execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteResult {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub metadata: ExecutionMetadata,
}

/// Execution metadata
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExecutionMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuel_consumed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_used_mb: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logs: Vec<String>,
}

impl ExecuteResult {
    pub fn success(output: serde_json::Value) -> Self {
        Self {
            status: "ok".to_string(),
            output: Some(output),
            error: None,
            metadata: ExecutionMetadata::default(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            status: "error".to_string(),
            output: None,
            error: Some(message.into()),
            metadata: ExecutionMetadata::default(),
        }
    }

    pub fn with_metadata(mut self, metadata: ExecutionMetadata) -> Self {
        self.metadata = metadata;
        self
    }
}

// Python standard library modules (not external dependencies)
const PYTHON_STDLIB: &[&str] = &[
    "abc", "argparse", "ast", "asyncio", "base64", "collections", "contextlib",
    "copy", "csv", "dataclasses", "datetime", "decimal", "difflib", "enum",
    "functools", "glob", "gzip", "hashlib", "heapq", "html", "http", "importlib",
    "inspect", "io", "itertools", "json", "logging", "math", "mimetypes",
    "multiprocessing", "operator", "os", "pathlib", "pickle", "platform",
    "pprint", "queue", "random", "re", "shutil", "signal", "socket", "sqlite3",
    "statistics", "string", "struct", "subprocess", "sys", "tempfile", "textwrap",
    "threading", "time", "traceback", "typing", "unittest", "urllib", "uuid",
    "warnings", "weakref", "xml", "zipfile", "zlib",
];

/// Detect dependencies from a script file
fn detect_dependencies(path: &Path, script_type: &ScriptType) -> Vec<String> {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let mut deps = HashSet::new();

    match script_type {
        ScriptType::Python => {
            // Detect Python imports
            for line in content.lines() {
                let line = line.trim();

                // import module or import module as alias
                if line.starts_with("import ") {
                    let rest = line.strip_prefix("import ").unwrap().trim();
                    // Handle "import a, b, c" and "import a as x"
                    for part in rest.split(',') {
                        let module = part.split_whitespace().next().unwrap_or("");
                        let root = module.split('.').next().unwrap_or(module);
                        if !root.is_empty() && !PYTHON_STDLIB.contains(&root) {
                            deps.insert(format!("python:{}", root));
                        }
                    }
                }
                // from module import ...
                else if line.starts_with("from ") {
                    if let Some(rest) = line.strip_prefix("from ") {
                        let module = rest.split_whitespace().next().unwrap_or("");
                        let root = module.split('.').next().unwrap_or(module);
                        if !root.is_empty() && !PYTHON_STDLIB.contains(&root) {
                            deps.insert(format!("python:{}", root));
                        }
                    }
                }
            }
        }
        ScriptType::Bash => {
            // Detect common commands used in bash scripts
            let common_tools = [
                "curl", "wget", "jq", "yq", "awk", "sed", "grep", "git", "docker",
                "kubectl", "aws", "gcloud", "az", "terraform", "ansible", "ffmpeg",
                "imagemagick", "convert", "pdftk", "ghostscript", "node", "npm",
                "yarn", "python", "python3", "pip", "pip3", "ruby", "gem", "go",
                "cargo", "rustc", "java", "mvn", "gradle",
            ];

            for tool in common_tools {
                // Look for tool usage (simple heuristic)
                if content.contains(&format!("{} ", tool))
                    || content.contains(&format!("${}", tool))
                    || content.contains(&format!("`{}", tool))
                    || content.contains(&format!("$({}", tool))
                {
                    deps.insert(format!("system:{}", tool));
                }
            }
        }
    }

    let mut result: Vec<_> = deps.into_iter().collect();
    result.sort();
    result
}
