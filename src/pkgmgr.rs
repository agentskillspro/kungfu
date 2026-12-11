//! Package manager for skills
//!
//! Provides brew-style package management:
//! - update: Sync registry index (SQLite)
//! - search: Search skills by name/description
//! - install: Download and install skills
//! - list: List installed skills
//!
//! Supports multiple registries with priority ordering and authentication.

use rusqlite::{params, Connection, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::config::{
    AuthConfig, Config, RegistryAuthType, RegistryConfig, RegistryType, ScanEnforce,
};
use crate::error::{Error, Result};

/// Registry URL used when one is configured but not named.
///
/// This used to be `https://skills.sh` — a catalogue we do not operate — which
/// meant a fresh install of kungfu searched and installed somebody else's index
/// by default, and sent every query there. kungfu is the self-hosted server, so
/// there is no public default any more: set `KUNGFU_REGISTRY` or a
/// `[[registry]]` entry.
///
/// The AgentSkillsPro marketplace is a registry of type `agentskillspro`
/// (see `crate::asp`).
#[allow(dead_code)] // default used once registry-sync lands
pub const DEFAULT_REGISTRY: &str = "";

/// Parsed skill reference with optional registry prefix
/// Supports formats like "skill-name" or "registry:skill-name"
#[derive(Debug, Clone, PartialEq)]
pub struct SkillRef {
    /// Optional registry name/identifier (e.g., "myorg/skills")
    pub registry: Option<String>,
    /// Skill name
    pub name: String,
}

// Constructors for programmatic SkillRef building, used by deferred registry work.
#[allow(dead_code)]
impl SkillRef {
    /// Create a new skill reference
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            registry: None,
            name: name.into(),
        }
    }

    /// Create a new skill reference with registry
    pub fn with_registry(registry: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            registry: Some(registry.into()),
            name: name.into(),
        }
    }
}

/// Parse a skill reference from a string
/// Supports: "skill-name" or "registry:skill-name"
pub fn parse_skill_ref(spec: &str) -> SkillRef {
    if let Some(pos) = spec.find(':') {
        SkillRef {
            registry: Some(spec[..pos].to_string()),
            name: spec[pos + 1..].to_string(),
        }
    } else {
        SkillRef {
            registry: None,
            name: spec.to_string(),
        }
    }
}

/// Parse a GitHub tap specification into a RegistryConfig
/// Supports formats: "owner/repo" or "owner/repo@branch"
pub fn parse_github_tap(repo_spec: &str, name: Option<&str>) -> Result<RegistryConfig> {
    let (repo, branch) = if let Some(at_pos) = repo_spec.find('@') {
        (&repo_spec[..at_pos], &repo_spec[at_pos + 1..])
    } else {
        (repo_spec, "main")
    };

    // Validate format: "owner/repo"
    if repo.matches('/').count() != 1 {
        return Err(Error::Validation(format!(
            "Invalid GitHub repo format '{}'. Expected 'owner/repo' or 'owner/repo@branch'",
            repo_spec
        )));
    }

    Ok(RegistryConfig {
        name: name.unwrap_or(repo).to_string(),
        url: format!("https://github.com/{}", repo),
        registry_type: RegistryType::Github,
        github_repo: Some(repo.to_string()),
        branch: branch.to_string(),
        priority: 50,                   // Default priority for taps
        auth: RegistryAuthType::Github, // Use GITHUB_TOKEN if available
        enabled: true,
        auth_key_name: None,
        last_sync: None,
    })
}

/// GitHub API tree response
#[derive(Debug, Deserialize)]
struct GitHubTree {
    tree: Vec<GitHubTreeItem>,
}

/// Single item in GitHub tree
#[derive(Debug, Deserialize)]
struct GitHubTreeItem {
    path: String,
    #[serde(rename = "type")]
    item_type: String,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    size: Option<u64>,
}

/// Most files taken from one skill folder on GitHub.
const MAX_GITHUB_FILES: usize = 500;

/// Information about a skill discovered in a GitHub repository
#[derive(Debug, Clone)]
// Deserialized from the GitHub API; not every field is read yet.
#[allow(dead_code)]
pub struct GitHubSkillInfo {
    /// Skill name (directory name)
    pub name: String,
    /// Path within the repo
    pub path: String,
    /// Raw GitHub URL for downloading files
    pub raw_base_url: String,
}

/// Skill index entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEntry {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: Option<String>,
    pub license: Option<String>,
    pub checksum: String,
    pub download_url: String,
    pub downloads: u64,
    pub published_at: String,
    pub tags: Vec<String>,
    pub dependencies: Vec<String>,
    /// Whether the skill is verified
    #[serde(default)]
    pub verified: bool,
    /// Timestamp when skill was verified
    #[serde(default)]
    pub verified_at: Option<String>,
    /// Who verified the skill
    #[serde(default)]
    pub verified_by: Option<String>,
    /// Source registry name (populated during search)
    #[serde(default)]
    pub source_registry: Option<String>,
    /// Source repository URL
    #[serde(default)]
    pub source_repo: Option<String>,
    /// Price in cents, for registries that sell skills (0 = free)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cents: Option<i64>,
}

/// skills.sh API search response
#[derive(Debug, Deserialize)]
// Deserialized from the skills.sh search API; not every field is read yet.
#[allow(dead_code)]
pub struct SkillsShSearchResponse {
    pub query: String,
    pub skills: Vec<SkillsShSkill>,
    pub count: usize,
}

/// skills.sh skill entry from API
#[derive(Debug, Deserialize)]
// Deserialized from the skills.sh search API; not every field is read yet.
#[allow(dead_code)]
pub struct SkillsShSkill {
    /// Full ID (e.g., "vercel-labs/agent-skills/vercel-react-best-practices")
    pub id: String,
    /// Skill ID (e.g., "vercel-react-best-practices")
    #[serde(rename = "skillId")]
    pub skill_id: String,
    /// Display name
    pub name: String,
    /// Install count
    pub installs: u64,
    /// Source repository (e.g., "vercel-labs/agent-skills")
    pub source: String,
}

impl SkillsShSkill {
    /// Convert to SkillEntry
    pub fn to_skill_entry(&self) -> SkillEntry {
        SkillEntry {
            name: self.skill_id.clone(),
            version: "latest".to_string(),
            description: format!("Skill from {}", self.source),
            author: Some(
                self.source
                    .split('/')
                    .next()
                    .unwrap_or("unknown")
                    .to_string(),
            ),
            license: None,
            checksum: String::new(),
            download_url: format!("https://github.com/{}", self.source),
            downloads: self.installs,
            published_at: String::new(),
            tags: vec![],
            dependencies: vec![],
            verified: false,
            verified_at: None,
            verified_by: None,
            source_registry: Some("skills.sh".to_string()),
            source_repo: Some(format!("https://github.com/{}", self.source)),
            price_cents: None,
        }
    }
}

/// Registry state for a single registry
pub struct RegistryState {
    /// Registry configuration
    pub config: RegistryConfig,
    /// Path to index database for this registry
    pub index_path: PathBuf,
}

/// Package manager state
pub struct PackageManager {
    /// Path to the data directory (`config::data_dir()`, default ~/.kungfu)
    config_dir: PathBuf,
    /// Path to installed skills
    skills_dir: PathBuf,
    /// Multiple registry configurations (sorted by priority, highest first)
    registries: Vec<RegistryState>,
    /// Authentication configuration
    auth_config: AuthConfig,
    /// HTTP client for requests
    client: reqwest::Client,
    /// What a security scan of a freshly downloaded skill may veto
    scan_enforce: ScanEnforce,
}

/// Largest total uncompressed size accepted from a skill archive.
const MAX_ARCHIVE_BYTES: u64 = 100 * 1024 * 1024;
/// Most entries accepted from a skill archive.
const MAX_ARCHIVE_ENTRIES: usize = 10_000;

/// Registry-supplied names and versions become directory names, so they must
/// be a single, plain path component.
fn validate_path_component(kind: &str, value: &str) -> Result<()> {
    let ok = !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'));
    if ok {
        Ok(())
    } else {
        Err(Error::Validation(format!(
            "refusing to install: invalid skill {} {:?} from registry",
            kind, value
        )))
    }
}

/// Extract a zip archive into `dest`, rejecting entries that would land
/// outside it (zip-slip) and archives that expand beyond sane limits.
pub(crate) fn extract_zip_safely(bytes: &[u8], dest: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| Error::Validation(format!("Invalid zip: {}", e)))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(Error::Validation(format!(
            "archive has {} entries (limit {})",
            archive.len(),
            MAX_ARCHIVE_ENTRIES
        )));
    }

    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| Error::Validation(format!("Zip error: {}", e)))?;
        let rel = file.enclosed_name().ok_or_else(|| {
            Error::Validation(format!(
                "archive entry escapes the skill directory: {:?}",
                file.name()
            ))
        })?;
        let outpath = dest.join(rel);

        if file.is_dir() {
            fs::create_dir_all(&outpath)?;
            continue;
        }
        if file.is_symlink() {
            return Err(Error::Validation(format!(
                "archive entry is a symlink, which is not allowed: {:?}",
                file.name()
            )));
        }
        if let Some(parent) = outpath.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut outfile = fs::File::create(&outpath)?;
        let remaining = MAX_ARCHIVE_BYTES.saturating_sub(total);
        let written = std::io::copy(&mut (&mut file).take(remaining + 1), &mut outfile)?;
        total += written;
        if total > MAX_ARCHIVE_BYTES {
            return Err(Error::Validation(format!(
                "archive expands beyond {} MB",
                MAX_ARCHIVE_BYTES / 1024 / 1024
            )));
        }
    }
    Ok(())
}

/// Version recorded for a skill in a registry: `version` (or
/// `metadata.version`) from SKILL.md, or 1.0.0.
pub fn skill_version(manifest: &crate::skill::SkillManifest) -> String {
    manifest
        .declared_version()
        .unwrap_or_else(|| "1.0.0".to_string())
}

/// Zip a skill directory: every file except hidden files, build output
/// (`target/`) and existing zips. Entries are sorted and timestamps fixed, so
/// the same skill always produces the same bytes (and checksum).
pub fn create_skill_zip(skill_dir: &Path) -> Result<Vec<u8>> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn collect(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "target" || name.ends_with(".zip") {
                continue;
            }
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                collect(root, &path, out)?;
            } else if file_type.is_file() {
                out.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    collect(skill_dir, skill_dir, &mut files)?;
    if !files.iter().any(|f| f == Path::new("SKILL.md")) {
        return Err(Error::Validation(format!(
            "{} has no SKILL.md",
            skill_dir.display()
        )));
    }

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for rel in files {
        let full = skill_dir.join(&rel);
        #[allow(unused_mut)]
        let mut options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            options = options.unix_permissions(fs::metadata(&full)?.permissions().mode() & 0o755);
        }
        let name = rel.to_string_lossy().replace('\\', "/");
        zip.start_file(name, options)
            .map_err(|e| Error::Internal(format!("zip error: {}", e)))?;
        zip.write_all(&fs::read(&full)?)?;
    }
    let cursor = zip
        .finish()
        .map_err(|e| Error::Internal(format!("zip error: {}", e)))?;
    Ok(cursor.into_inner())
}

/// Index file for a registry. Names like "owner/repo" (GitHub taps) must not
/// turn into subdirectories.
fn index_file_name(registry_name: &str) -> String {
    let safe: String = registry_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("index-{}.db", safe)
}

/// Whether two URLs share scheme, host and port.
fn same_origin(a: &str, b: &str) -> bool {
    match (reqwest::Url::parse(a), reqwest::Url::parse(b)) {
        (Ok(a), Ok(b)) => {
            a.scheme() == b.scheme()
                && a.host_str() == b.host_str()
                && a.port_or_known_default() == b.port_or_known_default()
        }
        _ => false,
    }
}

/// Resolve a registry-relative URL (`packages/x.zip`) against the registry's
/// base URL. Absolute URLs are returned unchanged.
fn resolve_registry_url(base: &str, url: &str) -> String {
    if url.contains("://") {
        url.to_string()
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            url.trim_start_matches("./").trim_start_matches('/')
        )
    }
}

impl PackageManager {
    /// Create a package manager from configuration
    pub fn from_config(config: &Config) -> Result<Self> {
        let config_dir = crate::config::data_dir();
        let skills_dir = config_dir.join("skills");

        // Create directories if needed
        fs::create_dir_all(&config_dir)?;
        fs::create_dir_all(&skills_dir)?;

        // Sort registries by priority (descending - higher priority first)
        let mut registry_configs: Vec<_> = config
            .registry
            .iter()
            .filter(|r| r.enabled)
            .cloned()
            .collect();
        registry_configs.sort_by_key(|a| std::cmp::Reverse(a.priority));

        // If no registries configured, use default
        if registry_configs.is_empty() {
            registry_configs.push(RegistryConfig::default());
        }

        // Initialize registry states
        let registries: Vec<RegistryState> = registry_configs
            .into_iter()
            .map(|cfg| {
                let index_path = config_dir.join(index_file_name(&cfg.name));
                RegistryState {
                    config: cfg,
                    index_path,
                }
            })
            .collect();

        // Create HTTP client
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("kungfu-runtime/0.1")
            .build()
            .map_err(|e| Error::Internal(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            config_dir,
            skills_dir,
            registries,
            auth_config: config.auth.clone(),
            client,
            scan_enforce: config.scan.enforce,
        })
    }

    /// Override the configured scan enforcement (e.g. `install --scan-strict`).
    pub fn set_scan_enforce(&mut self, enforce: ScanEnforce) {
        self.scan_enforce = enforce;
    }

    /// Create an empty staging directory for a download, next to the final
    /// location so the later rename stays on one filesystem.
    fn staging_dir(&self, entry: &SkillEntry) -> Result<PathBuf> {
        validate_path_component("name", &entry.name)?;
        validate_path_component("version", &entry.version)?;
        let staging = self.skills_dir.join(".staging").join(format!(
            "{}-{}",
            entry.name,
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&staging)?;
        Ok(staging)
    }

    /// Scan a staged download, then move it into place and record it.
    /// With `ScanEnforce::Block`, Critical findings abort the install and
    /// nothing is left behind.
    fn finalize_install(&self, entry: &SkillEntry, staging: &Path) -> Result<InstallResult> {
        let outcome = (|| -> Result<InstallResult> {
            if self.scan_enforce != ScanEnforce::Off {
                let mut result = crate::scan::scan_skill(staging)?;
                result.skill_name = entry.name.clone();
                if result.overall_status != crate::scan::SecurityStatus::Clean {
                    crate::scan::print_scan_result(&result, false);
                }
                if self.scan_enforce == ScanEnforce::Block
                    && result.overall_status == crate::scan::SecurityStatus::Critical
                {
                    return Err(Error::Validation(format!(
                        "security scan found critical issues in {} {}; not installed \
                         (scan enforcement is \"block\")",
                        entry.name, entry.version
                    )));
                }
            }

            let skill_dir = self.skills_dir.join(&entry.name).join(&entry.version);
            if skill_dir.exists() {
                fs::remove_dir_all(&skill_dir)?;
            }
            if let Some(parent) = skill_dir.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(staging, &skill_dir)?;

            let conn = self.open_installed_db()?;
            conn.execute(
                "INSERT OR REPLACE INTO installed (name, version, installed_at, source_registry) VALUES (?, ?, datetime('now'), ?)",
                params![entry.name, entry.version, entry.source_registry],
            )
            .map_err(|e| Error::Internal(format!("Failed to record installation: {}", e)))?;

            Ok(InstallResult {
                name: entry.name.clone(),
                version: entry.version.clone(),
                already_installed: false,
                upgraded: false,
            })
        })();
        if staging.exists() {
            let _ = fs::remove_dir_all(staging);
        }
        outcome
    }

    /// Get authorization header for a registry
    fn get_auth_header(&self, registry: &RegistryConfig) -> Option<String> {
        match registry.auth {
            RegistryAuthType::None => None,
            RegistryAuthType::Github => {
                // Try config first, then environment variable
                self.auth_config
                    .github_token
                    .as_ref()
                    .filter(|t| !t.is_empty())
                    .cloned()
                    .or_else(|| std::env::var("GITHUB_TOKEN").ok())
                    .map(|token| format!("Bearer {}", token))
            }
            RegistryAuthType::ApiKey => registry.auth_key_name.as_ref().and_then(|key_name| {
                self.auth_config
                    .api_keys
                    .get(key_name)
                    .filter(|v| !v.is_empty())
                    .cloned()
                    .or_else(|| {
                        // KUNGFU_AUTH_ACME_REGISTRY for key_name "acme-registry"
                        let env_name =
                            format!("KUNGFU_AUTH_{}", key_name.to_uppercase().replace('-', "_"));
                        std::env::var(&env_name).ok()
                    })
                    .map(|key| format!("Bearer {}", key))
            }),
        }
    }

    /// Create a request with appropriate auth headers
    /// Fetch bytes from a registry URL. `file://` URLs read from disk, so an
    /// air-gapped registry can be a directory (or a mounted share).
    async fn fetch_registry_bytes(&self, registry: &RegistryConfig, url: &str) -> Result<Vec<u8>> {
        if let Some(path) = url.strip_prefix("file://") {
            return fs::read(path).map_err(|e| {
                Error::Internal(format!(
                    "Registry '{}': cannot read {}: {}",
                    registry.name, path, e
                ))
            });
        }
        // Registry credentials go only to the registry's own origin; a
        // package hosted elsewhere is fetched without them.
        let response = if same_origin(&registry.url, url) {
            self.authenticated_get(registry, url).await?
        } else {
            self.client
                .get(url)
                .send()
                .await
                .map_err(|e| Error::Internal(format!("Request failed: {}", e)))?
        };
        if !response.status().is_success() {
            return Err(Error::Internal(format!(
                "Registry '{}' returned {} for {}",
                registry.name,
                response.status(),
                url
            )));
        }
        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| Error::Internal(format!("Failed to download {}: {}", url, e)))
    }

    async fn authenticated_get(
        &self,
        registry: &RegistryConfig,
        url: &str,
    ) -> Result<reqwest::Response> {
        let mut request = self.client.get(url);

        if let Some(auth_header) = self.get_auth_header(registry) {
            request = request.header("Authorization", auth_header);
        }

        request = request.header("Accept", "application/octet-stream");

        let response = request
            .send()
            .await
            .map_err(|e| Error::Internal(format!("Request failed: {}", e)))?;

        // Handle auth errors specifically
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(Error::Internal(format!(
                "Authentication failed for registry '{}'. Check your credentials.",
                registry.name
            )));
        }

        if response.status() == reqwest::StatusCode::FORBIDDEN {
            return Err(Error::Internal(format!(
                "Access denied to registry '{}'. Check repository permissions.",
                registry.name
            )));
        }

        Ok(response)
    }

    /// Get list of configured registries
    /// Each registry with the path of its local index.
    pub fn registry_states(&self) -> Vec<(&RegistryConfig, &Path)> {
        self.registries
            .iter()
            .map(|r| (&r.config, r.index_path.as_path()))
            .collect()
    }

    pub fn list_registries(&self) -> Vec<&RegistryConfig> {
        self.registries.iter().map(|r| &r.config).collect()
    }

    /// Add a new registry configuration
    pub fn add_registry(&mut self, config: RegistryConfig) -> Result<()> {
        // Check for duplicate name
        if self.registries.iter().any(|r| r.config.name == config.name) {
            return Err(Error::Internal(format!(
                "Registry '{}' already exists",
                config.name
            )));
        }
        let index_path = self.config_dir.join(index_file_name(&config.name));
        self.registries.push(RegistryState { config, index_path });
        self.registries
            .sort_by_key(|a| std::cmp::Reverse(a.config.priority));
        Ok(())
    }

    /// Remove a registry by name
    pub fn remove_registry(&mut self, name: &str) -> Result<()> {
        let idx = self
            .registries
            .iter()
            .position(|r| r.config.name == name)
            .ok_or_else(|| Error::RegistryNotFound(format!("Registry '{}' not found", name)))?;

        let removed = self.registries.remove(idx);
        // Remove cached index file if it exists
        let _ = std::fs::remove_file(&removed.index_path);
        Ok(())
    }

    /// Initialize or open the index database at the given path
    fn open_index_at(&self, index_path: &Path) -> Result<Connection> {
        let conn = Connection::open(index_path)
            .map_err(|e| Error::Internal(format!("Failed to open index: {}", e)))?;

        // Create tables if they don't exist (with new verified fields)
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS skills (
                name TEXT PRIMARY KEY,
                version TEXT NOT NULL,
                description TEXT NOT NULL,
                author TEXT,
                license TEXT,
                checksum TEXT NOT NULL,
                download_url TEXT NOT NULL,
                downloads INTEGER DEFAULT 0,
                published_at TEXT,
                tags TEXT,
                dependencies TEXT,
                verified INTEGER DEFAULT 0,
                verified_at TEXT,
                verified_by TEXT,
                source_repo TEXT
            );

            CREATE TABLE IF NOT EXISTS installed (
                name TEXT PRIMARY KEY,
                version TEXT NOT NULL,
                installed_at TEXT NOT NULL,
                pinned INTEGER DEFAULT 0,
                source_registry TEXT
            );

            CREATE TABLE IF NOT EXISTS metadata (
                key TEXT PRIMARY KEY,
                value TEXT
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS skills_fts USING fts5(
                name,
                description,
                tags,
                content='skills',
                content_rowid='rowid'
            );
            "#,
        )
        .map_err(|e| Error::Internal(format!("Failed to create tables: {}", e)))?;

        Ok(conn)
    }

    /// Open the installed skills database (in config dir)
    fn open_installed_db(&self) -> Result<Connection> {
        let installed_path = self.config_dir.join("installed.db");
        self.open_index_at(&installed_path)
    }

    /// Sync the index from all registries
    pub async fn update(&self) -> Result<UpdateResult> {
        let mut total_skills = 0;
        let mut registries_updated = 0;
        let mut registries_failed = Vec::new();

        for registry in &self.registries {
            println!("Updating registry '{}'...", registry.config.name);

            match self.update_single_registry(registry).await {
                Ok(count) => {
                    total_skills += count;
                    registries_updated += 1;
                    println!("  {} skills from '{}'", count, registry.config.name);
                }
                Err(e) => {
                    if registry.index_path.exists() {
                        println!(
                            "  Warning: Could not update '{}', using cache: {}",
                            registry.config.name, e
                        );
                        if let Ok(count) = self.count_skills_in_index(&registry.index_path) {
                            total_skills += count;
                        }
                    } else {
                        println!(
                            "  Error: Failed to update '{}': {}",
                            registry.config.name, e
                        );
                        registries_failed.push(registry.config.name.clone());
                    }
                }
            }
        }

        Ok(UpdateResult {
            skills_count: total_skills,
            success: registries_failed.is_empty(),
            registries_updated,
            registries_failed,
        })
    }

    /// Update a specific registry by name
    pub async fn update_registry(&self, name: &str) -> Result<usize> {
        let registry = self
            .registries
            .iter()
            .find(|r| r.config.name == name)
            .ok_or_else(|| Error::Internal(format!("Registry '{}' not found", name)))?;

        self.update_single_registry(registry).await
    }

    /// Update a single registry (dispatches by registry type)
    async fn update_single_registry(&self, registry: &RegistryState) -> Result<usize> {
        match registry.config.registry_type {
            RegistryType::Standard => self.update_standard_registry(registry).await,
            RegistryType::Github => self.update_github_registry(registry).await,
            RegistryType::SkillsSh => {
                // skills.sh doesn't need index sync - we query the API directly
                println!(
                    "Registry '{}' uses skills.sh API (no index sync needed)",
                    registry.config.name
                );
                Ok(0)
            }
            RegistryType::AgentSkillsPro => {
                // Searched live; check it answers so `update` catches a bad URL.
                self.asp_client(&registry.config).search("", false).await?;
                println!(
                    "Registry '{}' is an AgentSkillsPro API (searched live, no index to sync)",
                    registry.config.name
                );
                Ok(0)
            }
        }
    }

    /// Update a standard registry (downloads pre-built index.db)
    async fn update_standard_registry(&self, registry: &RegistryState) -> Result<usize> {
        // Build index URL (for GitHub raw: {base_url}/index.db)
        let index_url = resolve_registry_url(&registry.config.url, "index.db");
        let bytes = self
            .fetch_registry_bytes(&registry.config, &index_url)
            .await?;

        // Atomic update: write temp, then rename
        let temp_path = registry.index_path.with_extension("tmp");
        fs::write(&temp_path, &bytes)?;
        fs::rename(&temp_path, &registry.index_path)?;

        self.count_skills_in_index(&registry.index_path)
    }

    /// Update a GitHub tap registry (discovers skills and builds local index)
    async fn update_github_registry(&self, registry: &RegistryState) -> Result<usize> {
        // Discover skills from GitHub repo
        let skills = self.discover_github_skills(registry).await?;

        if skills.is_empty() {
            println!("  No skills found in repository");
            return Ok(0);
        }

        // Generate local index from discovered skills
        self.generate_github_index(registry, skills).await
    }

    /// Discover skills in a GitHub repository by finding SKILL.md files
    async fn discover_github_skills(
        &self,
        registry: &RegistryState,
    ) -> Result<Vec<GitHubSkillInfo>> {
        let repo = registry
            .config
            .github_repo
            .as_ref()
            .ok_or_else(|| Error::Config("Missing github_repo for GitHub registry".into()))?;
        let branch = &registry.config.branch;

        // Parse owner/repo
        let (owner, repo_name) = repo
            .split_once('/')
            .ok_or_else(|| Error::Validation(format!("Invalid repo format: {}", repo)))?;

        // Use GitHub API to get repository tree
        let tree_url = format!(
            "https://api.github.com/repos/{}/{}/git/trees/{}?recursive=1",
            owner, repo_name, branch
        );

        let mut request = self
            .client
            .get(&tree_url)
            .header("User-Agent", "kungfu-runtime")
            .header("Accept", "application/vnd.github.v3+json");

        // Add auth header if available
        if let Some(auth_header) = self.get_auth_header(&registry.config) {
            request = request.header("Authorization", auth_header);
        }

        let response = request
            .send()
            .await
            .map_err(|e| Error::GitHubApi(format!("Failed to fetch repo tree: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(Error::GitHubApi(format!(
                "GitHub API returned {}: {}",
                status, body
            )));
        }

        let tree: GitHubTree = response
            .json()
            .await
            .map_err(|e| Error::GitHubApi(format!("Failed to parse tree response: {}", e)))?;

        // Find all SKILL.md files and extract their parent directories
        let mut skills = Vec::new();
        for item in tree.tree {
            if item.path.ends_with("/SKILL.md") || item.path == "SKILL.md" {
                let skill_dir = if item.path == "SKILL.md" {
                    String::new()
                } else {
                    item.path.trim_end_matches("/SKILL.md").to_string()
                };

                // Extract skill name from path (last component)
                let skill_name = if skill_dir.is_empty() {
                    repo_name.to_string() // Root SKILL.md, use repo name
                } else {
                    skill_dir
                        .split('/')
                        .next_back()
                        .unwrap_or(&skill_dir)
                        .to_string()
                };

                let raw_base_url = if skill_dir.is_empty() {
                    format!(
                        "https://raw.githubusercontent.com/{}/{}/{}",
                        owner, repo_name, branch
                    )
                } else {
                    format!(
                        "https://raw.githubusercontent.com/{}/{}/{}/{}",
                        owner, repo_name, branch, skill_dir
                    )
                };

                skills.push(GitHubSkillInfo {
                    name: skill_name,
                    path: skill_dir,
                    raw_base_url,
                });
            }
        }

        Ok(skills)
    }

    /// Generate local index.db from discovered GitHub skills
    async fn generate_github_index(
        &self,
        registry: &RegistryState,
        skills: Vec<GitHubSkillInfo>,
    ) -> Result<usize> {
        // Open/create the index database
        let conn = self.open_index_at(&registry.index_path)?;

        // Clear existing entries
        conn.execute("DELETE FROM skills", [])
            .map_err(|e| Error::Internal(format!("Failed to clear skills: {}", e)))?;

        let mut count = 0;
        for skill_info in skills {
            // Fetch SKILL.md content
            let skill_md_url = format!("{}/SKILL.md", skill_info.raw_base_url);

            let response = self
                .authenticated_get(&registry.config, &skill_md_url)
                .await;
            let response = match response {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("  Warning: Failed to fetch {}: {}", skill_info.name, e);
                    continue;
                }
            };

            if !response.status().is_success() {
                eprintln!(
                    "  Warning: Failed to fetch SKILL.md for {}",
                    skill_info.name
                );
                continue;
            }

            let content = match response.text().await {
                Ok(c) => c,
                Err(e) => {
                    eprintln!(
                        "  Warning: Failed to read SKILL.md for {}: {}",
                        skill_info.name, e
                    );
                    continue;
                }
            };

            // Parse the frontmatter to extract skill metadata
            let (name, version, description) = match self.parse_skill_frontmatter(&content) {
                Some(meta) => meta,
                None => {
                    eprintln!("  Warning: Invalid SKILL.md format for {}", skill_info.name);
                    continue;
                }
            };

            // Calculate checksum of SKILL.md
            let mut hasher = Sha256::new();
            hasher.update(content.as_bytes());
            let checksum = hex::encode(hasher.finalize());

            // Insert into index
            conn.execute(
                r#"INSERT OR REPLACE INTO skills
                   (name, version, description, checksum, download_url, source_repo, published_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'))"#,
                params![
                    name,
                    version,
                    description,
                    checksum,
                    skill_info.raw_base_url,
                    registry.config.github_repo,
                ],
            )
            .map_err(|e| Error::Internal(format!("Failed to insert skill: {}", e)))?;

            count += 1;
        }

        // Update last sync time
        conn.execute(
            "INSERT OR REPLACE INTO metadata (key, value) VALUES ('last_sync', datetime('now'))",
            [],
        )
        .ok();

        Ok(count)
    }

    /// Parse SKILL.md frontmatter to extract name, version, description
    fn parse_skill_frontmatter(&self, content: &str) -> Option<(String, String, String)> {
        // Check for YAML frontmatter (starts with ---)
        if !content.starts_with("---") {
            return None;
        }

        // Find the closing ---
        let rest = &content[3..];
        let end_idx = rest.find("---")?;
        let frontmatter = &rest[..end_idx].trim();

        // Simple YAML parsing for name, version, description
        let mut name = None;
        let mut version = None;
        let mut description = None;

        for line in frontmatter.lines() {
            let line = line.trim();
            if let Some(value) = line.strip_prefix("name:") {
                name = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            } else if let Some(value) = line.strip_prefix("description:") {
                description = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            } else if let Some(value) = line.strip_prefix("version:") {
                version = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            }
        }

        let name = name?;
        let description = description.unwrap_or_else(|| "No description".to_string());
        let version = version.unwrap_or_else(|| "1.0.0".to_string());

        Some((name, version, description))
    }

    /// Count skills in an index database
    fn count_skills_in_index(&self, index_path: &Path) -> Result<usize> {
        let conn = self.open_index_at(index_path)?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM skills", [], |row| row.get(0))
            .unwrap_or(0);

        // Update last sync time
        conn.execute(
            "INSERT OR REPLACE INTO metadata (key, value) VALUES ('last_sync', datetime('now'))",
            [],
        )
        .ok();

        Ok(count as usize)
    }

    /// Search skills by query across all registries (sync - for local registries only)
    pub fn search(&self, query: &str) -> Result<Vec<SkillEntry>> {
        self.search_with_options(query, None, false)
    }

    /// Search only verified skills (sync)
    #[allow(dead_code)] // verified-only search, exposed by deferred registry work
    pub fn search_verified(&self, query: &str) -> Result<Vec<SkillEntry>> {
        self.search_with_options(query, None, true)
    }

    /// Async search that supports skills.sh API
    pub async fn search_async(&self, query: &str) -> Result<Vec<SkillEntry>> {
        self.search_with_options_async(query, None, false).await
    }

    /// Async search with options - supports skills.sh and local registries
    pub async fn search_with_options_async(
        &self,
        query: &str,
        registry_filter: Option<&str>,
        verified_only: bool,
    ) -> Result<Vec<SkillEntry>> {
        let mut all_results: std::collections::HashMap<String, SkillEntry> =
            std::collections::HashMap::new();

        // Search in priority order (higher priority registries first)
        for registry in &self.registries {
            // Apply registry filter if specified
            if let Some(filter) = registry_filter {
                if registry.config.name != filter {
                    continue;
                }
            }

            // Handle skills.sh registry type
            if registry.config.registry_type == RegistryType::SkillsSh {
                match self.search_skills_sh(query, &registry.config).await {
                    Ok(results) => {
                        for mut skill in results {
                            skill.source_registry = Some(registry.config.name.clone());
                            all_results.entry(skill.name.clone()).or_insert(skill);
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "Warning: Failed to search skills.sh registry '{}': {}",
                            registry.config.name, e
                        );
                    }
                }
                continue;
            }

            if registry.config.registry_type == RegistryType::AgentSkillsPro {
                match self
                    .asp_client(&registry.config)
                    .search(query, verified_only)
                    .await
                {
                    Ok(results) => {
                        for skill in results {
                            all_results.entry(skill.name.clone()).or_insert(skill);
                        }
                    }
                    Err(e) => eprintln!("Warning: {}", e),
                }
                continue;
            }

            // For local registries, check if index exists
            if !registry.index_path.exists() {
                continue;
            }

            match self.search_single_registry(query, registry, verified_only) {
                Ok(results) => {
                    for mut skill in results {
                        skill.source_registry = Some(registry.config.name.clone());
                        all_results.entry(skill.name.clone()).or_insert(skill);
                    }
                }
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to search registry '{}': {}",
                        registry.config.name, e
                    );
                }
            }
        }

        let mut results: Vec<_> = all_results.into_values().collect();
        results.sort_by_key(|a| std::cmp::Reverse(a.downloads));
        Ok(results)
    }

    /// Search the skills.sh API
    async fn search_skills_sh(
        &self,
        query: &str,
        config: &RegistryConfig,
    ) -> Result<Vec<SkillEntry>> {
        let client = reqwest::Client::new();
        let url = format!("{}/api/search", config.url.trim_end_matches('/'));

        let response = client
            .get(&url)
            .query(&[("q", query)])
            .send()
            .await
            .map_err(|e| Error::Http(format!("Failed to search skills.sh: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Http(format!(
                "skills.sh search failed with status: {}",
                response.status()
            )));
        }

        let search_response: SkillsShSearchResponse = response
            .json::<SkillsShSearchResponse>()
            .await
            .map_err(|e| Error::Internal(format!("Failed to parse skills.sh response: {}", e)))?;

        Ok(search_response
            .skills
            .into_iter()
            .map(|skill: SkillsShSkill| skill.to_skill_entry())
            .collect())
    }

    /// Search with options: registry filter and verified filter (sync - for local registries)
    pub fn search_with_options(
        &self,
        query: &str,
        registry_filter: Option<&str>,
        verified_only: bool,
    ) -> Result<Vec<SkillEntry>> {
        let mut all_results: std::collections::HashMap<String, SkillEntry> =
            std::collections::HashMap::new();

        // Search in priority order (higher priority registries first)
        for registry in &self.registries {
            // Apply registry filter if specified
            if let Some(filter) = registry_filter {
                if registry.config.name != filter {
                    continue;
                }
            }

            // Live registries are searched by search_with_options_async
            if matches!(
                registry.config.registry_type,
                RegistryType::SkillsSh | RegistryType::AgentSkillsPro
            ) {
                continue;
            }

            if !registry.index_path.exists() {
                continue;
            }

            match self.search_single_registry(query, registry, verified_only) {
                Ok(results) => {
                    for mut skill in results {
                        skill.source_registry = Some(registry.config.name.clone());
                        // Only add if not already found (higher priority wins)
                        all_results.entry(skill.name.clone()).or_insert(skill);
                    }
                }
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to search registry '{}': {}",
                        registry.config.name, e
                    );
                }
            }
        }

        let mut results: Vec<_> = all_results.into_values().collect();
        results.sort_by_key(|a| std::cmp::Reverse(a.downloads));
        Ok(results)
    }

    /// Search a single registry
    fn search_single_registry(
        &self,
        query: &str,
        registry: &RegistryState,
        verified_only: bool,
    ) -> Result<Vec<SkillEntry>> {
        let conn = self.open_index_at(&registry.index_path)?;

        let verified_clause = if verified_only {
            "AND verified = 1"
        } else {
            ""
        };

        let sql = format!(
            r#"
            SELECT name, version, description, author, license,
                   checksum, download_url, downloads, published_at,
                   tags, dependencies,
                   COALESCE(verified, 0) as verified,
                   verified_at, verified_by, source_repo
            FROM skills
            WHERE (name LIKE ?1 OR description LIKE ?1) {}
            ORDER BY downloads DESC
            LIMIT 50
            "#,
            verified_clause
        );

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        let pattern = format!("%{}%", query);
        let skills = stmt
            .query_map([&pattern], |row| {
                Ok(SkillEntry {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    description: row.get(2)?,
                    author: row.get(3)?,
                    license: row.get(4)?,
                    checksum: row.get(5)?,
                    download_url: row.get(6)?,
                    downloads: row.get::<_, i64>(7)? as u64,
                    published_at: row.get(8).unwrap_or_default(),
                    tags: row
                        .get::<_, String>(9)
                        .map(|s| s.split(',').map(|t| t.trim().to_string()).collect())
                        .unwrap_or_default(),
                    dependencies: row
                        .get::<_, String>(10)
                        .map(|s| s.split(',').map(|d| d.trim().to_string()).collect())
                        .unwrap_or_default(),
                    verified: row.get::<_, i32>(11).unwrap_or(0) != 0,
                    verified_at: row.get(12).ok(),
                    verified_by: row.get(13).ok(),
                    source_registry: None, // Set by caller
                    source_repo: row.get(14).ok(),
                    price_cents: None,
                })
            })
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        skills
            .collect::<SqliteResult<Vec<_>>>()
            .map_err(|e| Error::Internal(format!("Failed to collect results: {}", e)))
    }

    /// Get info about a specific skill (searches all registries)
    pub fn info(&self, name: &str) -> Result<Option<SkillEntry>> {
        // Search in priority order, return first found
        for registry in &self.registries {
            if !registry.index_path.exists() {
                continue;
            }

            if let Some(mut entry) = self.info_from_registry(name, registry)? {
                entry.source_registry = Some(registry.config.name.clone());
                return Ok(Some(entry));
            }
        }
        Ok(None)
    }

    /// Get info from a specific registry
    fn info_from_registry(
        &self,
        name: &str,
        registry: &RegistryState,
    ) -> Result<Option<SkillEntry>> {
        let conn = self.open_index_at(&registry.index_path)?;

        let mut stmt = conn
            .prepare(
                r#"
                SELECT name, version, description, author, license,
                       checksum, download_url, downloads, published_at,
                       tags, dependencies,
                       COALESCE(verified, 0) as verified,
                       verified_at, verified_by, source_repo
                FROM skills WHERE name = ?
                "#,
            )
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        let result = stmt.query_row([name], |row| {
            Ok(SkillEntry {
                name: row.get(0)?,
                version: row.get(1)?,
                description: row.get(2)?,
                author: row.get(3)?,
                license: row.get(4)?,
                checksum: row.get(5)?,
                download_url: row.get(6)?,
                downloads: row.get::<_, i64>(7)? as u64,
                published_at: row.get(8).unwrap_or_default(),
                tags: row
                    .get::<_, String>(9)
                    .map(|s| s.split(',').map(|t| t.trim().to_string()).collect())
                    .unwrap_or_default(),
                dependencies: row
                    .get::<_, String>(10)
                    .map(|s| s.split(',').map(|d| d.trim().to_string()).collect())
                    .unwrap_or_default(),
                verified: row.get::<_, i32>(11).unwrap_or(0) != 0,
                verified_at: row.get(12).ok(),
                verified_by: row.get(13).ok(),
                source_registry: None,
                source_repo: row.get(14).ok(),
                price_cents: None,
            })
        });

        match result {
            Ok(entry) => Ok(Some(entry)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(Error::Internal(format!("Query failed: {}", e))),
        }
    }

    /// Install a skill
    pub async fn install(&self, name: &str, version: Option<&str>) -> Result<InstallResult> {
        // Get skill info - try async search for skills.sh first
        let entry = self
            .info_async(name)
            .await?
            .ok_or_else(|| Error::SkillNotFound(name.to_string()))?;
        if let Some(wanted) = version {
            if wanted.trim_start_matches('v') != entry.version {
                return Err(Error::Validation(format!(
                    "{} {} is not in the registry (it has {}). kungfu installs the version the registry index lists",
                    entry.name, wanted, entry.version
                )));
            }
        }

        // Check if already installed
        if let Some(installed) = self.get_installed(name)? {
            if installed.version == entry.version {
                return Ok(InstallResult {
                    name: name.to_string(),
                    version: entry.version,
                    already_installed: true,
                    upgraded: false,
                });
            }
        }

        self.install_entry(&entry).await
    }

    /// Download and install `entry` from the registry it came from.
    async fn install_entry(&self, entry: &SkillEntry) -> Result<InstallResult> {
        let registry = entry
            .source_registry
            .as_ref()
            .and_then(|reg_name| self.registries.iter().find(|r| &r.config.name == reg_name));
        let registry_type = registry
            .map(|r| r.config.registry_type.clone())
            .unwrap_or(RegistryType::Standard);

        match registry_type {
            RegistryType::SkillsSh => self.install_from_skills_sh(entry).await,
            RegistryType::Github => self.install_from_github(entry).await,
            RegistryType::Standard => self.install_from_standard(entry).await,
            RegistryType::AgentSkillsPro => {
                let registry = registry.expect("an agentskillspro entry has its registry");
                self.install_from_asp(entry, &registry.config).await
            }
        }
    }

    /// A client for an AgentSkillsPro registry. Its key comes from the
    /// registry's `auth` setting, else a key saved under the registry's name
    /// (`kungfu auth api-key <name>`), else `ASP_API_KEY` (shared with the
    /// `asp` CLI); without one, free public skills still install.
    fn asp_client<'a>(&'a self, registry: &'a RegistryConfig) -> crate::asp::Client<'a> {
        let auth = self
            .get_auth_header(registry)
            .or_else(|| {
                self.auth_config
                    .api_keys
                    .get(&registry.name)
                    .filter(|k| !k.trim().is_empty())
                    .map(|k| format!("Bearer {}", k.trim()))
            })
            .or_else(|| {
                std::env::var("ASP_API_KEY")
                    .ok()
                    .filter(|k| !k.trim().is_empty())
                    .map(|k| format!("Bearer {}", k.trim()))
            });
        crate::asp::Client {
            http: &self.client,
            registry: &registry.name,
            base: &registry.url,
            auth,
        }
    }

    /// Install from an AgentSkillsPro registry: verified `.tar.zst` bundle.
    async fn install_from_asp(
        &self,
        entry: &SkillEntry,
        registry: &RegistryConfig,
    ) -> Result<InstallResult> {
        eprintln!(
            "Downloading {}@{} from {}...",
            entry.name, entry.version, registry.name
        );
        let (bundle, verdict) = self
            .asp_client(registry)
            .fetch_bundle(&entry.name, &entry.version)
            .await?;
        match &verdict {
            crate::asp::Verdict::Signed { key_id } => {
                eprintln!("  checksum and signature verified (key {})", key_id)
            }
            crate::asp::Verdict::Unsigned => eprintln!(
                "  warning: registry '{}' does not sign bundles; {} was checked against the \
                 sha256 it published, but its publisher is not authenticated",
                registry.name, entry.name
            ),
        }
        let staging = self.staging_dir(entry)?;
        if let Err(e) = crate::asp::unpack(&bundle, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(e);
        }
        if !staging.join("SKILL.md").is_file() {
            let _ = fs::remove_dir_all(&staging);
            return Err(Error::Validation(format!(
                "the bundle for {} has no SKILL.md at its root",
                entry.name
            )));
        }
        self.finalize_install(entry, &staging)
    }

    /// Get skill info from any registry, live ones included
    pub async fn info_async(&self, name: &str) -> Result<Option<SkillEntry>> {
        self.info_ref_async(&SkillRef {
            registry: None,
            name: name.to_string(),
        })
        .await
    }

    /// Look a skill up in priority order (or only in `skill_ref.registry`),
    /// asking live registries (skills.sh, AgentSkillsPro) as well as local
    /// indexes.
    pub async fn info_ref_async(&self, skill_ref: &SkillRef) -> Result<Option<SkillEntry>> {
        let name = skill_ref.name.as_str();
        let mut matched_filter = false;
        for registry in &self.registries {
            if let Some(filter) = &skill_ref.registry {
                let matches = registry.config.name == *filter
                    || registry.config.github_repo.as_deref() == Some(filter.as_str());
                if !matches {
                    continue;
                }
                matched_filter = true;
            }
            match registry.config.registry_type {
                RegistryType::AgentSkillsPro => {
                    match self.asp_client(&registry.config).get_skill(name).await {
                        Ok(Some(entry)) => return Ok(Some(entry)),
                        Ok(None) => {}
                        // Fatal when it is the registry the user named, or
                        // when the key was rejected (not the same as absent).
                        Err(e @ Error::Validation(_)) => return Err(e),
                        Err(e) if skill_ref.registry.is_some() => return Err(e),
                        Err(e) => eprintln!("Warning: {}", e),
                    }
                }
                RegistryType::SkillsSh => {
                    if let Ok(results) = self.search_skills_sh(name, &registry.config).await {
                        if let Some(mut entry) = results.into_iter().find(|e| e.name == name) {
                            entry.source_registry = Some(registry.config.name.clone());
                            return Ok(Some(entry));
                        }
                    }
                }
                RegistryType::Standard | RegistryType::Github => {
                    if !registry.index_path.exists() {
                        if skill_ref.registry.is_some() {
                            return Err(Error::RegistryNotFound(format!(
                                "Registry '{}' has no index. Run 'kungfu update' first.",
                                registry.config.name
                            )));
                        }
                        continue;
                    }
                    if let Some(mut entry) = self.info_from_registry(name, registry)? {
                        entry.source_registry = Some(registry.config.name.clone());
                        return Ok(Some(entry));
                    }
                }
            }
        }
        if let Some(filter) = &skill_ref.registry {
            if !matched_filter {
                return Err(Error::RegistryNotFound(filter.clone()));
            }
        }
        Ok(None)
    }

    /// Install from skills.sh (GitHub-based with dynamic path discovery)
    async fn install_from_skills_sh(&self, entry: &SkillEntry) -> Result<InstallResult> {
        println!("Downloading {} from skills.sh...", entry.name);

        // Parse the source repo (e.g., "https://github.com/vercel-labs/agent-skills")
        let source_repo = entry
            .source_repo
            .as_ref()
            .ok_or_else(|| Error::Internal("No source repo for skills.sh skill".to_string()))?;

        // Extract owner/repo from GitHub URL
        let repo_path = source_repo
            .trim_start_matches("https://github.com/")
            .trim_end_matches('/');

        let skill_dir = self.staging_dir(entry)?;
        let client = self.client.clone();

        // Use GitHub tree API to find the skill location
        let tree_url = format!(
            "https://api.github.com/repos/{}/git/trees/main?recursive=1",
            repo_path
        );

        let tree_response = client
            .get(&tree_url)
            .header("User-Agent", "kungfu")
            .send()
            .await
            .map_err(|e| Error::Http(format!("Failed to get repo tree: {}", e)))?;

        if !tree_response.status().is_success() {
            return Err(Error::Http(format!(
                "Failed to get repo tree: {}",
                tree_response.status()
            )));
        }

        let tree_data: serde_json::Value = tree_response
            .json()
            .await
            .map_err(|e| Error::Internal(format!("Failed to parse tree response: {}", e)))?;

        // Find directories that end with the skill name and contain SKILL.md or AGENTS.md
        let skill_name = &entry.name;
        let mut skill_base_path: Option<String> = None;

        if let Some(tree) = tree_data.get("tree").and_then(|t| t.as_array()) {
            // First, find directories ending with the skill name
            for item in tree {
                if let (Some(path), Some(item_type)) = (
                    item.get("path").and_then(|p| p.as_str()),
                    item.get("type").and_then(|t| t.as_str()),
                ) {
                    // Check if this is a file in a directory named after the skill
                    if item_type == "blob"
                        && (path.ends_with(&format!("{}/SKILL.md", skill_name))
                            || path.ends_with(&format!("{}/AGENTS.md", skill_name)))
                    {
                        // Extract the base path (directory containing the skill files)
                        if let Some(base) = path.rsplit_once('/') {
                            skill_base_path = Some(base.0.to_string());
                            break;
                        }
                    }
                }
            }
        }

        let base_path = skill_base_path.ok_or_else(|| {
            Error::Internal(format!(
                "Could not find skill '{}' in repository {}",
                skill_name, source_repo
            ))
        })?;

        println!("Found skill at: {}", base_path);

        // Download the whole skill folder (scripts and resources included)
        if let Err(e) = self
            .download_github_dir(repo_path, "main", &base_path, &skill_dir, None)
            .await
        {
            let _ = fs::remove_dir_all(&skill_dir);
            return Err(e);
        }

        let result = self.finalize_install(entry, &skill_dir)?;
        println!("Installed {} from skills.sh", entry.name);
        Ok(result)
    }

    /// Install from a standard registry (zip package)
    async fn install_from_standard(&self, entry: &SkillEntry) -> Result<InstallResult> {
        println!("Downloading {}@{}...", entry.name, entry.version);

        // Package URLs in an index may be relative to the registry
        let registry = entry
            .source_registry
            .as_ref()
            .and_then(|name| self.registries.iter().find(|r| &r.config.name == name))
            .map(|r| r.config.clone())
            .ok_or_else(|| Error::Internal(format!("Unknown registry for {}", entry.name)))?;
        let url = resolve_registry_url(&registry.url, &entry.download_url);
        let bytes = self.fetch_registry_bytes(&registry, &url).await?;

        // Verify checksum
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let checksum = hex::encode(hasher.finalize());

        if checksum != entry.checksum {
            return Err(Error::Validation(format!(
                "Checksum mismatch: expected {}, got {}",
                entry.checksum, checksum
            )));
        }

        let staging = self.staging_dir(entry)?;
        if let Err(e) = extract_zip_safely(&bytes, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(e);
        }

        let result = self.finalize_install(entry, &staging)?;
        println!("Installed {} version {}", entry.name, entry.version);
        Ok(result)
    }

    /// Install from a GitHub tap (download individual files)
    async fn install_from_github(&self, entry: &SkillEntry) -> Result<InstallResult> {
        println!(
            "Downloading {}@{} from GitHub...",
            entry.name, entry.version
        );

        let skill_dir = self.staging_dir(entry)?;

        // Get registry config to access auth
        let registry_config = entry
            .source_registry
            .as_ref()
            .and_then(|reg_name| self.registries.iter().find(|r| &r.config.name == reg_name))
            .map(|r| &r.config);

        // download_url is https://raw.githubusercontent.com/<owner>/<repo>/<branch>[/<dir>]
        let location = entry
            .download_url
            .strip_prefix("https://raw.githubusercontent.com/")
            .map(|rest| rest.splitn(4, '/').collect::<Vec<_>>());
        let Some([owner, repo, branch, rest @ ..]) = location.as_deref() else {
            let _ = fs::remove_dir_all(&skill_dir);
            return Err(Error::Validation(format!(
                "unexpected GitHub location for {}: {}",
                entry.name, entry.download_url
            )));
        };
        let dir = rest.first().copied().unwrap_or("");
        if let Err(e) = self
            .download_github_dir(
                &format!("{}/{}", owner, repo),
                branch,
                dir,
                &skill_dir,
                registry_config,
            )
            .await
        {
            let _ = fs::remove_dir_all(&skill_dir);
            return Err(e);
        }

        let result = self.finalize_install(entry, &skill_dir)?;
        println!("Installed {} version {}", entry.name, entry.version);
        Ok(result)
    }

    /// Download every file under `dir` of a GitHub repository into `dest`,
    /// keeping the layout. Symlinks are skipped; file count, total size and
    /// paths are checked before anything is fetched.
    async fn download_github_dir(
        &self,
        owner_repo: &str,
        branch: &str,
        dir: &str,
        dest: &Path,
        registry_config: Option<&RegistryConfig>,
    ) -> Result<usize> {
        let tree_url = format!(
            "https://api.github.com/repos/{}/git/trees/{}?recursive=1",
            owner_repo, branch
        );
        let tree: GitHubTree = serde_json::from_slice(
            &self
                .download_github_file(&tree_url, registry_config)
                .await?,
        )
        .map_err(|e| Error::GitHubApi(format!("Failed to parse repository tree: {}", e)))?;

        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{}/", dir.trim_end_matches('/'))
        };
        let files: Vec<_> = tree
            .tree
            .into_iter()
            .filter(|i| i.item_type == "blob" && i.mode != "120000")
            .filter(|i| i.path.starts_with(&prefix))
            .collect();
        if files.len() > MAX_GITHUB_FILES {
            return Err(Error::Validation(format!(
                "{}/{} has {} files (limit {})",
                owner_repo,
                dir,
                files.len(),
                MAX_GITHUB_FILES
            )));
        }
        let total: u64 = files.iter().filter_map(|f| f.size).sum();
        if total > MAX_ARCHIVE_BYTES {
            return Err(Error::Validation(format!(
                "{}/{} is {} MB (limit {} MB)",
                owner_repo,
                dir,
                total / 1024 / 1024,
                MAX_ARCHIVE_BYTES / 1024 / 1024
            )));
        }
        if !files
            .iter()
            .any(|f| f.path == format!("{}SKILL.md", prefix))
        {
            return Err(Error::Validation(format!(
                "no SKILL.md in {}/{}",
                owner_repo, dir
            )));
        }

        for file in &files {
            let rel = &file.path[prefix.len()..];
            let out = crate::fsutil::safe_join(dest, rel)?;
            let url = format!(
                "https://raw.githubusercontent.com/{}/{}/{}",
                owner_repo, branch, file.path
            );
            let bytes = self.download_github_file(&url, registry_config).await?;
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out, bytes)?;
        }
        println!("  Downloaded {} files", files.len());
        Ok(files.len())
    }

    /// Download a file from GitHub with optional authentication
    async fn download_github_file(
        &self,
        url: &str,
        registry_config: Option<&RegistryConfig>,
    ) -> Result<Vec<u8>> {
        let mut request = self.client.get(url).header("User-Agent", "kungfu-runtime");

        if let Some(config) = registry_config {
            if let Some(auth_header) = self.get_auth_header(config) {
                request = request.header("Authorization", auth_header);
            }
        }

        let response = request
            .send()
            .await
            .map_err(|e| Error::Http(format!("Failed to download {}: {}", url, e)))?;

        if !response.status().is_success() {
            return Err(Error::Http(format!(
                "Failed to download {}: {}",
                url,
                response.status()
            )));
        }

        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| Error::Http(format!("Failed to read response: {}", e)))
    }

    /// Install a skill using a SkillRef (supports registry prefix)
    pub async fn install_ref(
        &self,
        skill_ref: &SkillRef,
        version: Option<&str>,
    ) -> Result<InstallResult> {
        // Get skill info with optional registry filter
        let entry = self
            .info_ref_async(skill_ref)
            .await?
            .ok_or_else(|| Error::SkillNotFound(skill_ref.name.clone()))?;
        if let Some(wanted) = version {
            if wanted.trim_start_matches('v') != entry.version {
                return Err(Error::Validation(format!(
                    "{} {} is not in the registry (it has {}). kungfu installs the version the registry index lists",
                    entry.name, wanted, entry.version
                )));
            }
        }

        // Check if already installed
        if let Some(installed) = self.get_installed(&entry.name)? {
            if installed.version == entry.version {
                return Ok(InstallResult {
                    name: entry.name.clone(),
                    version: entry.version,
                    already_installed: true,
                    upgraded: false,
                });
            }
        }

        self.install_entry(&entry).await
    }

    /// Get installed skill info
    pub fn get_installed(&self, name: &str) -> Result<Option<InstalledSkill>> {
        let conn = self.open_installed_db()?;

        let result = conn.query_row(
            "SELECT name, version, installed_at, pinned, source_registry FROM installed WHERE name = ?",
            [name],
            |row| {
                Ok(InstalledSkill {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    installed_at: row.get(2)?,
                    pinned: row.get::<_, i32>(3)? != 0,
                    source_registry: row.get(4).ok(),
                })
            },
        );

        match result {
            Ok(entry) => Ok(Some(entry)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(Error::Internal(format!("Query failed: {}", e))),
        }
    }

    /// List installed skills
    pub fn list_installed(&self) -> Result<Vec<InstalledSkill>> {
        let conn = self.open_installed_db()?;

        let mut stmt = conn
            .prepare("SELECT name, version, installed_at, pinned, source_registry FROM installed ORDER BY name")
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        let skills = stmt
            .query_map([], |row| {
                Ok(InstalledSkill {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    installed_at: row.get(2)?,
                    pinned: row.get::<_, i32>(3)? != 0,
                    source_registry: row.get(4).ok(),
                })
            })
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        skills
            .collect::<SqliteResult<Vec<_>>>()
            .map_err(|e| Error::Internal(format!("Failed to collect results: {}", e)))
    }

    /// Uninstall a skill
    pub fn uninstall(&self, name: &str) -> Result<()> {
        // Check if installed
        let installed = self
            .get_installed(name)?
            .ok_or_else(|| Error::SkillNotFound(format!("Skill {} is not installed", name)))?;

        // Remove files
        let skill_dir = self.skills_dir.join(name);
        if skill_dir.exists() {
            fs::remove_dir_all(&skill_dir)?;
        }

        // Remove from database
        let conn = self.open_installed_db()?;
        conn.execute("DELETE FROM installed WHERE name = ?", [name])
            .map_err(|e| Error::Internal(format!("Failed to remove from database: {}", e)))?;

        println!("Uninstalled {} version {}", name, installed.version);

        Ok(())
    }

    /// Get skills directory path
    #[allow(dead_code)]
    pub fn skills_dir(&self) -> &Path {
        &self.skills_dir
    }

    /// Upgrade installed skills
    pub async fn upgrade(&self, name: Option<&str>) -> Result<Vec<InstallResult>> {
        let installed = self.list_installed()?;
        let mut results = Vec::new();

        let skills_to_upgrade: Vec<_> = if let Some(n) = name {
            installed.into_iter().filter(|s| s.name == n).collect()
        } else {
            installed
        };

        for skill in skills_to_upgrade {
            // Skip pinned skills
            if skill.pinned {
                println!("Skipping {} (pinned)", skill.name);
                continue;
            }

            // Check if there's a newer version
            if let Some(entry) = self.info(&skill.name)? {
                if entry.version != skill.version {
                    println!(
                        "Upgrading {} from {} to {}...",
                        skill.name, skill.version, entry.version
                    );
                    let result = self.install(&skill.name, None).await?;
                    if !result.already_installed {
                        results.push(result);
                    }
                }
            }
        }

        Ok(results)
    }

    /// Pin a skill to its current version
    pub fn pin(&self, name: &str) -> Result<()> {
        let conn = self.open_installed_db()?;

        let rows = conn
            .execute("UPDATE installed SET pinned = 1 WHERE name = ?", [name])
            .map_err(|e| Error::Internal(format!("Failed to pin skill: {}", e)))?;

        if rows == 0 {
            return Err(Error::SkillNotFound(format!(
                "Skill {} is not installed",
                name
            )));
        }

        Ok(())
    }

    /// Unpin a skill
    pub fn unpin(&self, name: &str) -> Result<()> {
        let conn = self.open_installed_db()?;

        let rows = conn
            .execute("UPDATE installed SET pinned = 0 WHERE name = ?", [name])
            .map_err(|e| Error::Internal(format!("Failed to unpin skill: {}", e)))?;

        if rows == 0 {
            return Err(Error::SkillNotFound(format!(
                "Skill {} is not installed",
                name
            )));
        }

        Ok(())
    }

    /// Resolve dependencies for a skill
    /// Returns a list of skills to install in dependency order (topological sort)
    pub fn resolve_dependencies(&self, name: &str) -> Result<Vec<String>> {
        let mut resolved: Vec<String> = Vec::new();
        let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut in_stack: std::collections::HashSet<String> = std::collections::HashSet::new();

        self.resolve_deps_recursive(name, &mut resolved, &mut visited, &mut in_stack)?;

        Ok(resolved)
    }

    /// Recursive helper for dependency resolution with cycle detection
    fn resolve_deps_recursive(
        &self,
        name: &str,
        resolved: &mut Vec<String>,
        visited: &mut std::collections::HashSet<String>,
        in_stack: &mut std::collections::HashSet<String>,
    ) -> Result<()> {
        // Check for circular dependency
        if in_stack.contains(name) {
            return Err(Error::Validation(format!(
                "Circular dependency detected: {}",
                name
            )));
        }

        // Skip if already resolved
        if visited.contains(name) {
            return Ok(());
        }

        // Mark as being processed
        in_stack.insert(name.to_string());

        // Get skill info
        if let Some(entry) = self.info(name)? {
            // Resolve each dependency first
            for dep in &entry.dependencies {
                // Parse dependency (format: "name" or "name@version")
                let dep_name = dep.split('@').next().unwrap_or(dep);
                self.resolve_deps_recursive(dep_name, resolved, visited, in_stack)?;
            }
        }

        // Remove from processing stack
        in_stack.remove(name);

        // Mark as visited and add to resolved list
        visited.insert(name.to_string());
        resolved.push(name.to_string());

        Ok(())
    }

    /// Install a skill with all its dependencies
    /// Install a skill and its dependencies. The skill itself keeps the
    /// registry and version the user asked for; dependencies come from
    /// whichever registry lists them first.
    pub async fn install_with_deps(
        &self,
        skill_ref: &SkillRef,
        version: Option<&str>,
    ) -> Result<Vec<InstallResult>> {
        let name = skill_ref.name.as_str();
        // Resolve dependencies
        let deps = self.resolve_dependencies(name)?;

        // Filter out already installed dependencies
        let to_install: Vec<_> = deps
            .iter()
            .filter(|dep| self.get_installed(dep).ok().flatten().is_none())
            .cloned()
            .collect();

        if to_install.is_empty() {
            // Already installed
            return Ok(vec![InstallResult {
                name: name.to_string(),
                version: match self.get_installed(name)? {
                    Some(installed) => installed.version,
                    None => self.info(name)?.map(|e| e.version).unwrap_or_default(),
                },
                already_installed: true,
                upgraded: false,
            }]);
        }

        // Install each dependency in order, then the skill itself
        let mut results = Vec::new();
        for dep in &to_install {
            let result = if dep == name {
                self.install_ref(skill_ref, version).await?
            } else {
                println!("Installing dependency: {}", dep);
                self.install(dep, None).await?
            };
            results.push(result);
        }

        Ok(results)
    }

    /// Get all dependencies of a skill (flat list)
    #[allow(dead_code)]
    pub fn get_dependencies(&self, name: &str) -> Result<Vec<String>> {
        if let Some(entry) = self.info(name)? {
            Ok(entry.dependencies.clone())
        } else {
            Ok(Vec::new())
        }
    }

    /// Check if all dependencies of a skill are installed
    pub fn check_dependencies(&self, name: &str) -> Result<Vec<String>> {
        let deps = self.resolve_dependencies(name)?;
        let mut missing = Vec::new();

        for dep in deps {
            if dep == name {
                continue; // Skip the skill itself
            }
            if self.get_installed(&dep)?.is_none() {
                missing.push(dep);
            }
        }

        Ok(missing)
    }
}

/// Result of update operation
#[derive(Debug)]
pub struct UpdateResult {
    pub skills_count: usize,
    pub success: bool,
    /// Number of registries successfully updated
    pub registries_updated: usize,
    /// Names of registries that failed to update
    pub registries_failed: Vec<String>,
}

/// Result of install operation
#[derive(Debug)]
pub struct InstallResult {
    pub name: String,
    pub version: String,
    pub already_installed: bool,
    #[allow(dead_code)]
    pub upgraded: bool,
}

/// Installed skill info
#[derive(Debug, Clone, Serialize)]
pub struct InstalledSkill {
    pub name: String,
    pub version: String,
    pub installed_at: String,
    pub pinned: bool,
    /// Which registry this skill was installed from
    pub source_registry: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::same_origin;

    #[test]
    fn index_file_names_stay_in_the_data_dir() {
        assert_eq!(
            super::index_file_name("agentskillspro/kungfu"),
            "index-agentskillspro_kungfu.db"
        );
        assert_eq!(super::index_file_name("../x"), "index-.._x.db");
    }

    #[test]
    fn credentials_stay_on_the_registry_origin() {
        let reg = "https://skills.example.internal/registry";
        assert!(same_origin(
            reg,
            "https://skills.example.internal/packages/a.zip"
        ));
        assert!(same_origin(reg, "https://skills.example.internal:443/x"));
        assert!(!same_origin(reg, "https://cdn.example.net/a.zip"));
        assert!(!same_origin(reg, "http://skills.example.internal/a.zip"));
        assert!(!same_origin(
            reg,
            "https://skills.example.internal.evil.net/a.zip"
        ));
    }
}
