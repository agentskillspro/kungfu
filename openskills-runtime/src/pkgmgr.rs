//! Package manager for skills
//!
//! Provides brew-style package management:
//! - update: Sync registry index (SQLite)
//! - search: Search skills by name/description
//! - install: Download and install skills
//! - list: List installed skills

use rusqlite::{params, Connection, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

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
}

/// Package manager state
pub struct PackageManager {
    /// Path to config directory (~/.openskills)
    #[allow(dead_code)]
    config_dir: PathBuf,
    /// Path to index database
    index_path: PathBuf,
    /// Path to installed skills
    skills_dir: PathBuf,
    /// Registry URL
    registry_url: String,
}

impl PackageManager {
    /// Create a new package manager instance
    pub fn new() -> Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| Error::Config("Could not determine home directory".to_string()))?;

        let config_dir = home.join(".openskills");
        let index_path = config_dir.join("index.db");
        let skills_dir = config_dir.join("skills");

        // Create directories if needed
        fs::create_dir_all(&config_dir)?;
        fs::create_dir_all(&skills_dir)?;

        Ok(Self {
            config_dir,
            index_path,
            skills_dir,
            registry_url: DEFAULT_REGISTRY.to_string(),
        })
    }

    /// Initialize or open the index database
    fn open_index(&self) -> Result<Connection> {
        let conn = Connection::open(&self.index_path)
            .map_err(|e| Error::Internal(format!("Failed to open index: {}", e)))?;

        // Create tables if they don't exist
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
                dependencies TEXT
            );

            CREATE TABLE IF NOT EXISTS installed (
                name TEXT PRIMARY KEY,
                version TEXT NOT NULL,
                installed_at TEXT NOT NULL,
                pinned INTEGER DEFAULT 0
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

    /// Sync the index from the registry
    pub async fn update(&self) -> Result<UpdateResult> {
        println!("Updating skill index from {}...", self.registry_url);

        // Download index.db from registry
        let index_url = format!("{}/index.db", self.registry_url);

        let client = reqwest::Client::new();
        let response = client.get(&index_url).send().await;

        match response {
            Ok(resp) if resp.status().is_success() => {
                let bytes = resp.bytes().await
                    .map_err(|e| Error::Internal(format!("Failed to download index: {}", e)))?;

                // Write to temp file first, then rename
                let temp_path = self.index_path.with_extension("tmp");
                fs::write(&temp_path, &bytes)?;
                fs::rename(&temp_path, &self.index_path)?;

                let conn = self.open_index()?;
                let count: i64 = conn
                    .query_row("SELECT COUNT(*) FROM skills", [], |row| row.get(0))
                    .unwrap_or(0);

                // Update last sync time
                conn.execute(
                    "INSERT OR REPLACE INTO metadata (key, value) VALUES ('last_sync', datetime('now'))",
                    [],
                ).ok();

                Ok(UpdateResult {
                    skills_count: count as usize,
                    success: true,
                })
            }
            Ok(resp) => {
                Err(Error::Internal(format!(
                    "Registry returned status: {}",
                    resp.status()
                )))
            }
            Err(e) => {
                // If registry is not available, check if we have a local index
                if self.index_path.exists() {
                    println!("Warning: Could not reach registry, using cached index");
                    let conn = self.open_index()?;
                    let count: i64 = conn
                        .query_row("SELECT COUNT(*) FROM skills", [], |row| row.get(0))
                        .unwrap_or(0);

                    Ok(UpdateResult {
                        skills_count: count as usize,
                        success: false,
                    })
                } else {
                    Err(Error::Internal(format!(
                        "Could not reach registry and no cached index: {}",
                        e
                    )))
                }
            }
        }
    }

    /// Search skills by query
    pub fn search(&self, query: &str) -> Result<Vec<SkillEntry>> {
        let conn = self.open_index()?;

        // Try FTS search first
        let mut stmt = conn
            .prepare(
                r#"
                SELECT s.name, s.version, s.description, s.author, s.license,
                       s.checksum, s.download_url, s.downloads, s.published_at,
                       s.tags, s.dependencies
                FROM skills s
                WHERE s.name LIKE ?1 OR s.description LIKE ?1
                ORDER BY s.downloads DESC
                LIMIT 50
                "#,
            )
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
                })
            })
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        skills
            .collect::<SqliteResult<Vec<_>>>()
            .map_err(|e| Error::Internal(format!("Failed to collect results: {}", e)))
    }

    /// Get info about a specific skill
    pub fn info(&self, name: &str) -> Result<Option<SkillEntry>> {
        let conn = self.open_index()?;

        let mut stmt = conn
            .prepare(
                r#"
                SELECT name, version, description, author, license,
                       checksum, download_url, downloads, published_at,
                       tags, dependencies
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

        // Record installation
        let conn = self.open_index()?;
        conn.execute(
            "INSERT OR REPLACE INTO installed (name, version, installed_at) VALUES (?, ?, datetime('now'))",
            params![entry.name, entry.version],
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
        let conn = self.open_index()?;

        let result = conn.query_row(
            "SELECT name, version, installed_at, pinned FROM installed WHERE name = ?",
            [name],
            |row| {
                Ok(InstalledSkill {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    installed_at: row.get(2)?,
                    pinned: row.get::<_, i32>(3)? != 0,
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
        let conn = self.open_index()?;

        let mut stmt = conn
            .prepare("SELECT name, version, installed_at, pinned FROM installed ORDER BY name")
            .map_err(|e| Error::Internal(format!("Query failed: {}", e)))?;

        let skills = stmt
            .query_map([], |row| {
                Ok(InstalledSkill {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    installed_at: row.get(2)?,
                    pinned: row.get::<_, i32>(3)? != 0,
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
        let conn = self.open_index()?;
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
        let conn = self.open_index()?;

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
        let conn = self.open_index()?;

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
}
