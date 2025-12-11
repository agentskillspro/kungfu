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
use std::path::{Path, PathBuf};

use crate::config::{AuthConfig, Config, RegistryAuthType, RegistryConfig};
use crate::error::{Error, Result};

/// Default registry URL
pub const DEFAULT_REGISTRY: &str = "https://registry.openskills.dev";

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
    /// Path to config directory (~/.openskills)
    config_dir: PathBuf,
    /// Path to installed skills
    skills_dir: PathBuf,
    /// Multiple registry configurations (sorted by priority, highest first)
    registries: Vec<RegistryState>,
    /// Authentication configuration
    auth_config: AuthConfig,
    /// HTTP client for requests
    client: reqwest::Client,
}

impl PackageManager {
    /// Create a new package manager instance with default configuration
    pub fn new() -> Result<Self> {
        Self::from_config(&Config::default())
    }

    /// Create a package manager from configuration
    pub fn from_config(config: &Config) -> Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| Error::Config("Could not determine home directory".to_string()))?;

        let config_dir = home.join(".openskills");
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
        registry_configs.sort_by(|a, b| b.priority.cmp(&a.priority));

        // If no registries configured, use default
        if registry_configs.is_empty() {
            registry_configs.push(RegistryConfig::default());
        }

        // Initialize registry states
        let registries: Vec<RegistryState> = registry_configs
            .into_iter()
            .map(|cfg| {
                let index_path = config_dir.join(format!("index-{}.db", cfg.name));
                RegistryState {
                    config: cfg,
                    index_path,
                }
            })
            .collect();

        // Create HTTP client
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("openskills-runtime/0.1")
            .build()
            .map_err(|e| Error::Internal(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            config_dir,
            skills_dir,
            registries,
            auth_config: config.auth.clone(),
            client,
        })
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
                        // OPENSKILLS_AUTH_ACME_REGISTRY for key_name "acme-registry"
                        let env_name = format!(
                            "OPENSKILLS_AUTH_{}",
                            key_name.to_uppercase().replace('-', "_")
                        );
                        std::env::var(&env_name).ok()
                    })
                    .map(|key| format!("Bearer {}", key))
            }),
        }
    }

    /// Create a request with appropriate auth headers
    async fn authenticated_get(&self, registry: &RegistryConfig, url: &str) -> Result<reqwest::Response> {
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
    pub fn list_registries(&self) -> Vec<&RegistryConfig> {
        self.registries.iter().map(|r| &r.config).collect()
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
                        println!("  Error: Failed to update '{}': {}", registry.config.name, e);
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

    /// Update a single registry
    async fn update_single_registry(&self, registry: &RegistryState) -> Result<usize> {
        // Build index URL (for GitHub raw: {base_url}/index.db)
        let index_url = format!("{}/index.db", registry.config.url.trim_end_matches('/'));

        let response = self.authenticated_get(&registry.config, &index_url).await?;

        if !response.status().is_success() {
            return Err(Error::Internal(format!(
                "Registry '{}' returned status: {}",
                registry.config.name,
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| Error::Internal(format!("Failed to download index: {}", e)))?;

        // Atomic update: write temp, then rename
        let temp_path = registry.index_path.with_extension("tmp");
        fs::write(&temp_path, &bytes)?;
        fs::rename(&temp_path, &registry.index_path)?;

        self.count_skills_in_index(&registry.index_path)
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

    /// Search skills by query across all registries
    pub fn search(&self, query: &str) -> Result<Vec<SkillEntry>> {
        self.search_with_options(query, None, false)
    }

    /// Search only verified skills
    pub fn search_verified(&self, query: &str) -> Result<Vec<SkillEntry>> {
        self.search_with_options(query, None, true)
    }

    /// Search with options: registry filter and verified filter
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
        results.sort_by(|a, b| b.downloads.cmp(&a.downloads));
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
    fn info_from_registry(&self, name: &str, registry: &RegistryState) -> Result<Option<SkillEntry>> {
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
            })
        });

        match result {
            Ok(entry) => Ok(Some(entry)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(Error::Internal(format!("Query failed: {}", e))),
        }
    }

    /// Install a skill
    pub async fn install(&self, name: &str, _version: Option<&str>) -> Result<InstallResult> {
        // Get skill info
        let entry = self.info(name)?
            .ok_or_else(|| Error::SkillNotFound(name.to_string()))?;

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

        println!("Downloading {}@{}...", entry.name, entry.version);

        // Download the skill package
        let client = reqwest::Client::new();
        let response = client.get(&entry.download_url).send().await
            .map_err(|e| Error::Internal(format!("Download failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Internal(format!(
                "Download failed: {}",
                response.status()
            )));
        }

        let bytes = response.bytes().await
            .map_err(|e| Error::Internal(format!("Failed to read response: {}", e)))?;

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

        // Extract to skills directory
        let skill_dir = self.skills_dir.join(&entry.name).join(&entry.version);
        fs::create_dir_all(&skill_dir)?;

        // Extract zip
        let cursor = std::io::Cursor::new(bytes.to_vec());
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| Error::Internal(format!("Invalid zip: {}", e)))?;

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)
                .map_err(|e| Error::Internal(format!("Zip error: {}", e)))?;

            let outpath = skill_dir.join(file.name());

            if file.name().ends_with('/') {
                fs::create_dir_all(&outpath)?;
            } else {
                if let Some(parent) = outpath.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut outfile = fs::File::create(&outpath)?;
                std::io::copy(&mut file, &mut outfile)?;
            }
        }

        // Record installation (with source registry tracking)
        let conn = self.open_installed_db()?;
        conn.execute(
            "INSERT OR REPLACE INTO installed (name, version, installed_at, source_registry) VALUES (?, ?, datetime('now'), ?)",
            params![entry.name, entry.version, entry.source_registry],
        ).map_err(|e| Error::Internal(format!("Failed to record installation: {}", e)))?;

        println!("Installed {} version {}", entry.name, entry.version);

        Ok(InstallResult {
            name: entry.name,
            version: entry.version,
            already_installed: false,
            upgraded: false,
        })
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
        let installed = self.get_installed(name)?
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
                    println!("Upgrading {} from {} to {}...", skill.name, skill.version, entry.version);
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

        let rows = conn.execute(
            "UPDATE installed SET pinned = 1 WHERE name = ?",
            [name],
        ).map_err(|e| Error::Internal(format!("Failed to pin skill: {}", e)))?;

        if rows == 0 {
            return Err(Error::SkillNotFound(format!("Skill {} is not installed", name)));
        }

        Ok(())
    }

    /// Unpin a skill
    pub fn unpin(&self, name: &str) -> Result<()> {
        let conn = self.open_installed_db()?;

        let rows = conn.execute(
            "UPDATE installed SET pinned = 0 WHERE name = ?",
            [name],
        ).map_err(|e| Error::Internal(format!("Failed to unpin skill: {}", e)))?;

        if rows == 0 {
            return Err(Error::SkillNotFound(format!("Skill {} is not installed", name)));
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
    pub async fn install_with_deps(&self, name: &str) -> Result<Vec<InstallResult>> {
        // Resolve dependencies
        let deps = self.resolve_dependencies(name)?;

        // Filter out already installed dependencies
        let to_install: Vec<_> = deps.iter()
            .filter(|dep| self.get_installed(dep).ok().flatten().is_none())
            .cloned()
            .collect();

        if to_install.is_empty() {
            // Already installed
            return Ok(vec![InstallResult {
                name: name.to_string(),
                version: self.info(name)?.map(|e| e.version).unwrap_or_default(),
                already_installed: true,
                upgraded: false,
            }]);
        }

        // Install each dependency in order
        let mut results = Vec::new();
        for dep in &to_install {
            println!("Installing dependency: {}", dep);
            let result = self.install(dep, None).await?;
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
#[derive(Debug, Clone)]
pub struct InstalledSkill {
    pub name: String,
    pub version: String,
    pub installed_at: String,
    pub pinned: bool,
    /// Which registry this skill was installed from
    pub source_registry: Option<String>,
}
