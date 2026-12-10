//! Skill types and manifest handling
//!
//! Fully compatible with Claude Skills format (SKILL.md with YAML frontmatter).
//!
//! **Execution modes:**
//! - `script` - Native bash/python execution (Claude Skills standard)
//! - `wasm` - Sandboxed WebAssembly (KungFu extension for secure execution)
//!
//! **Directory structure (Claude Skills compatible):**
//! ```text
//! skill-name/
//! ├── SKILL.md           # Required: YAML frontmatter + instructions
//! ├── REFERENCE.md       # Optional: Reference docs
//! ├── scripts/           # Optional: Scripts (Claude Skills standard)
//! │   ├── main.py
//! │   └── helper.sh
//! └── skill.wasm         # Optional: WASM module (KungFu extension)
//! ```

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::error::{Error, Result};

/// Detected runtime type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeType {
    Script, // Claude Skills native
    Wasm,   // KungFu sandboxed
    None,   // Instructions only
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
            "SKILL.md must start with YAML frontmatter (---)".to_string(),
        ));
    }

    // Find the closing ---
    let after_first = &content[3..];
    let end_pos = after_first.find("\n---").ok_or_else(|| {
        Error::InvalidManifest("SKILL.md frontmatter must have closing ---".to_string())
    })?;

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
/// Compatible with Agent Skills open standard (agentskills.io) and Claude Skills format.
/// See: https://agentskills.io/specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillManifest {
    // === Agent Skills Standard Fields (Required) ===
    /// Skill name: lowercase letters, numbers, hyphens only, max 64 chars
    /// Cannot start/end with hyphen or contain consecutive hyphens (--)
    pub name: String,

    /// Description: max 1024 chars, should include trigger terms for discovery
    /// Cannot contain XML tags
    pub description: String,

    // === Agent Skills Standard Fields (Optional) ===
    /// Skill version (also accepted as `metadata.version`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,

    /// License name or reference to bundled license file
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,

    /// Environment requirements/compatibility notes (max 500 chars)
    /// e.g., "Designed for Claude Code" or "Requires network access"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<String>,

    /// Arbitrary metadata key-value pairs for additional properties
    /// Recommended to use unique key names to avoid conflicts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,

    /// Pre-approved tools list (space-delimited in YAML, parsed to Vec)
    /// e.g., "Bash(git:*) Bash(jq:*) Read"
    /// EXPERIMENTAL: Support varies by agent implementation
    #[serde(
        default,
        rename = "allowed-tools",
        skip_serializing_if = "Option::is_none"
    )]
    pub allowed_tools: Option<String>,

    // === KungFu Runtime Extensions ===
    /// Runtime configuration (KungFu extension)
    #[serde(default)]
    pub runtime: RuntimeSpec,

    /// Capability requirements (KungFu extension)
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

/// Runtime specification for a skill (KungFu extension)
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

    /// Hosts the skill may contact (and their subdomains); empty = any
    /// public host
    #[serde(default)]
    pub allowed_hosts: Vec<String>,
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

    /// Validate the manifest (Agent Skills specification rules)
    /// See: https://agentskills.io/specification
    pub fn validate(&self) -> Result<()> {
        // === Name validation ===
        // Max 64 characters, lowercase letters/numbers/hyphens only
        // Cannot start/end with hyphen, no consecutive hyphens, no XML tags

        if self.name.is_empty() {
            return Err(Error::InvalidManifest("name cannot be empty".to_string()));
        }

        if self.name.len() > 64 {
            return Err(Error::InvalidManifest(
                "name must be at most 64 characters".to_string(),
            ));
        }

        if !self
            .name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(Error::InvalidManifest(
                "name must contain only lowercase letters, numbers, and hyphens".to_string(),
            ));
        }

        if self.name.starts_with('-') || self.name.ends_with('-') {
            return Err(Error::InvalidManifest(
                "name cannot start or end with a hyphen".to_string(),
            ));
        }

        if self.name.contains("--") {
            return Err(Error::InvalidManifest(
                "name cannot contain consecutive hyphens (--)".to_string(),
            ));
        }

        if contains_xml_tags(&self.name) {
            return Err(Error::InvalidManifest(
                "name cannot contain XML tags".to_string(),
            ));
        }

        // Reserved words check (cannot contain "anthropic" or "claude")
        let name_lower = self.name.to_lowercase();
        if name_lower.contains("anthropic") || name_lower.contains("claude") {
            return Err(Error::InvalidManifest(
                "name cannot contain reserved words: 'anthropic', 'claude'".to_string(),
            ));
        }

        // === Description validation ===
        // Max 1024 chars, non-empty, no XML tags

        if self.description.is_empty() {
            return Err(Error::InvalidManifest(
                "description cannot be empty".to_string(),
            ));
        }

        if self.description.len() > 1024 {
            return Err(Error::InvalidManifest(
                "description must be at most 1024 characters".to_string(),
            ));
        }

        if contains_xml_tags(&self.description) {
            return Err(Error::InvalidManifest(
                "description cannot contain XML tags".to_string(),
            ));
        }

        // === Compatibility validation ===
        // Max 500 characters if present

        if let Some(ref compat) = self.compatibility {
            if compat.len() > 500 {
                return Err(Error::InvalidManifest(
                    "compatibility must be at most 500 characters".to_string(),
                ));
            }
        }

        Ok(())
    }

    /// The skill's version: top-level `version:` in the frontmatter, else
    /// `metadata.version`. None if the skill doesn't declare one.
    pub fn declared_version(&self) -> Option<String> {
        self.version
            .clone()
            .or_else(|| {
                self.metadata
                    .as_ref()
                    .and_then(|m| m.get("version"))
                    .cloned()
            })
            .filter(|v| !v.trim().is_empty())
    }

    /// Convert to API metadata format
    pub fn to_metadata(&self) -> SkillMetadata {
        let version = self.declared_version().unwrap_or_default();

        SkillMetadata {
            name: self.name.clone(),
            description: self.description.clone(),
            version,
            license: self.license.clone(),
            compatibility: self.compatibility.clone(),
            metadata: self.metadata.clone(),
            allowed_tools: self.allowed_tools.clone(),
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "allowed-tools")]
    pub allowed_tools: Option<String>,
    pub input_schema: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<serde_json::Value>,
}

/// Loaded skill with all assets
/// Resource limits a skill declares for itself.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DeclaredLimits {
    pub timeout_ms: Option<u64>,
    pub max_memory_mb: Option<u32>,
}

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
    #[allow(dead_code)] // populated during load; consumed by deferred dep-check
    pub all_dependencies: Vec<String>,

    /// Limits the skill asks for in skill.json (`runtime.timeout_ms`,
    /// `runtime.max_memory_mb`). They can only tighten the server's limits.
    pub declared_limits: DeclaredLimits,

    /// Markdown instructions (content after frontmatter)
    pub instructions: String,
}

impl LoadedSkill {
    /// Load a skill from a directory containing SKILL.md
    ///
    /// Auto-detects runtime type:
    /// 1. If scripts/ directory exists with .py/.sh files -> Script runtime (Claude Skills native)
    /// 2. If skill.wasm exists -> WASM runtime (KungFu sandboxed)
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
                                let rel_path =
                                    format!("scripts/{}", entry.file_name().to_string_lossy());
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

        // The first script is the entrypoint. Make the choice deterministic:
        // skill.json's execution.command if it names one, then main.*, then
        // run.*, then alphabetical; hidden files never win.
        let declared = std::fs::read_to_string(path.join("skill.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["execution"]["command"].as_str().map(str::to_string));
        scripts.sort_by_key(|s| {
            let file = s.path.trim_start_matches("scripts/");
            let stem = file.split('.').next().unwrap_or("");
            let rank = if declared.as_deref().is_some_and(|c| {
                c.split_whitespace()
                    .any(|w| w.trim_start_matches("./") == s.path)
            }) {
                0
            } else if file.starts_with('.') {
                4
            } else if stem == "main" {
                1
            } else if stem == "run" {
                2
            } else {
                3
            };
            (rank, file.to_string())
        });

        // Remove duplicates from dependencies
        all_dependencies.sort();
        all_dependencies.dedup();

        // Check for WASM module (KungFu extension)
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

        // skill.json can declare tighter limits and the I/O schemas
        let skill_json: serde_json::Value = std::fs::read_to_string(path.join("skill.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let declared_limits = DeclaredLimits {
            timeout_ms: skill_json["runtime"]["timeout_ms"].as_u64(),
            max_memory_mb: skill_json["runtime"]["max_memory_mb"]
                .as_u64()
                .and_then(|m| u32::try_from(m).ok()),
        };
        let mut manifest = manifest;
        if manifest.input_schema.is_null() && skill_json["input_schema"].is_object() {
            manifest.input_schema = skill_json["input_schema"].clone();
        }
        if manifest.output_schema.is_none() && skill_json["output_schema"].is_object() {
            manifest.output_schema = Some(skill_json["output_schema"].clone());
        }

        Ok(Self {
            manifest,
            path: path.to_path_buf(),
            runtime_type,
            wasm_bytes,
            scripts,
            all_dependencies,
            declared_limits,
            instructions,
        })
    }

    /// Get content from the skill (Level 2/3)
    pub fn get_content(&self, content_path: &str) -> Result<String> {
        let full_path = crate::fsutil::safe_join(&self.path, content_path)?;

        if full_path.is_file() {
            Ok(std::fs::read_to_string(&full_path)?)
        } else {
            Err(Error::SkillNotFound(format!(
                "Content not found: {}",
                content_path
            )))
        }
    }
}

/// Container request parameters
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContainerParams {
    /// Existing container ID (to reuse)
    #[serde(default)]
    pub id: Option<String>,
    /// Skills to activate in a new container
    #[serde(default)]
    pub skills: Vec<String>,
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
    /// Container for stateful execution (optional)
    #[serde(default)]
    pub container: Option<ContainerParams>,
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

/// Container info in execution response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerInfo {
    /// Container ID
    pub id: String,
    /// When the container expires
    pub expires_at: String,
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
    /// Container info (if container was used)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<ContainerInfo>,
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
            container: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            status: "error".to_string(),
            output: None,
            error: Some(message.into()),
            metadata: ExecutionMetadata::default(),
            container: None,
        }
    }

    pub fn with_metadata(mut self, metadata: ExecutionMetadata) -> Self {
        self.metadata = metadata;
        self
    }

    #[allow(dead_code)] // builder used once container runtime is wired to exec
    pub fn with_container(mut self, container: ContainerInfo) -> Self {
        self.container = Some(container);
        self
    }
}

/// Check if a string contains XML-like tags (e.g., <tag> or </tag>)
fn contains_xml_tags(s: &str) -> bool {
    // Simple heuristic: check for < followed by alphanumeric or / and ending with >
    let mut in_tag = false;
    let mut tag_start = 0;

    for (i, c) in s.char_indices() {
        if c == '<' {
            in_tag = true;
            tag_start = i;
        } else if c == '>' && in_tag {
            // Check if this looks like a tag (has content between < and >)
            let potential_tag = &s[tag_start + 1..i];
            if !potential_tag.is_empty() {
                // Check if it starts with alphanumeric or /
                let first_char = potential_tag.chars().next().unwrap();
                if first_char.is_ascii_alphabetic() || first_char == '/' {
                    return true;
                }
            }
            in_tag = false;
        }
    }

    false
}

// Python standard library modules (not external dependencies)
const PYTHON_STDLIB: &[&str] = &[
    "abc",
    "argparse",
    "ast",
    "asyncio",
    "base64",
    "collections",
    "contextlib",
    "copy",
    "csv",
    "dataclasses",
    "datetime",
    "decimal",
    "difflib",
    "enum",
    "functools",
    "glob",
    "gzip",
    "hashlib",
    "heapq",
    "html",
    "http",
    "importlib",
    "inspect",
    "io",
    "itertools",
    "json",
    "logging",
    "math",
    "mimetypes",
    "multiprocessing",
    "operator",
    "os",
    "pathlib",
    "pickle",
    "platform",
    "pprint",
    "queue",
    "random",
    "re",
    "shutil",
    "signal",
    "socket",
    "sqlite3",
    "statistics",
    "string",
    "struct",
    "subprocess",
    "sys",
    "tempfile",
    "textwrap",
    "threading",
    "time",
    "traceback",
    "typing",
    "unittest",
    "urllib",
    "uuid",
    "warnings",
    "weakref",
    "xml",
    "zipfile",
    "zlib",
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
                "curl",
                "wget",
                "jq",
                "yq",
                "awk",
                "sed",
                "grep",
                "git",
                "docker",
                "kubectl",
                "aws",
                "gcloud",
                "az",
                "terraform",
                "ansible",
                "ffmpeg",
                "imagemagick",
                "convert",
                "pdftk",
                "ghostscript",
                "node",
                "npm",
                "yarn",
                "python",
                "python3",
                "pip",
                "pip3",
                "ruby",
                "gem",
                "go",
                "cargo",
                "rustc",
                "java",
                "mvn",
                "gradle",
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

#[cfg(test)]
mod entrypoint_tests {
    use super::*;

    fn skill_with(files: &[&str], skill_json: Option<&str>) -> (LoadedSkill, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("SKILL.md"),
            "---\nname: e\ndescription: d\n---\n",
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("scripts")).unwrap();
        for f in files {
            std::fs::write(dir.path().join("scripts").join(f), "echo hi\n").unwrap();
        }
        if let Some(j) = skill_json {
            std::fs::write(dir.path().join("skill.json"), j).unwrap();
        }
        (LoadedSkill::from_dir(dir.path()).unwrap(), dir)
    }

    #[test]
    fn entrypoint_is_deterministic() {
        let (s, _d) = skill_with(&["zeta.sh", ".hidden.sh", "helper.py", "main.py"], None);
        assert_eq!(s.scripts[0].path, "scripts/main.py");
        let (s, _d) = skill_with(&["b.sh", "a.sh", ".z.sh"], None);
        assert_eq!(s.scripts[0].path, "scripts/a.sh");
        let (s, _d) = skill_with(
            &["main.py", "tool.sh"],
            Some(r#"{"execution": {"type": "script", "command": "scripts/tool.sh"}}"#),
        );
        assert_eq!(s.scripts[0].path, "scripts/tool.sh");
    }
}
