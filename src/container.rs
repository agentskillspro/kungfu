//! Container persistence for multi-turn skill workflows
//!
//! Provides session-like container management compatible with Claude's container API.
//! Containers persist state (files, env vars) across multiple skill executions.
//!
//! The container runtime is scaffolding that is wired into the server/CLI
//! incrementally; some request/response types and manager methods are not yet
//! reachable, so dead-code analysis is relaxed for this module.
#![allow(dead_code)]

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::error::{Error, Result};

/// Default container TTL (1 hour)
const DEFAULT_TTL_SECS: u64 = 3600;

/// Container ID prefix
const CONTAINER_ID_PREFIX: &str = "cnt_";

/// A container for skill execution state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Container {
    /// Unique container identifier (e.g., "cnt_01HX5K8V9...")
    pub id: String,
    /// When the container was created (ISO 8601)
    pub created_at: String,
    /// When the container expires (ISO 8601)
    pub expires_at: String,
    /// Skills activated in this container
    pub skills: Vec<String>,
    /// Environment variables for the container
    #[serde(default)]
    pub env_vars: HashMap<String, String>,
}

/// A file stored in a container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerFile {
    /// Container ID
    pub container_id: String,
    /// File path relative to container root
    pub file_path: String,
    /// File content (binary)
    #[serde(skip)]
    pub content: Vec<u8>,
    /// MIME type
    pub content_type: Option<String>,
    /// When the file was created/updated
    pub created_at: String,
}

/// Container request from client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerRequest {
    /// Existing container ID (reuse container)
    #[serde(default)]
    pub id: Option<String>,
    /// Skills to activate in the container (for new containers)
    #[serde(default)]
    pub skills: Vec<String>,
}

/// Container response to client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerResponse {
    /// Container ID
    pub id: String,
    /// When the container expires
    pub expires_at: String,
}

/// Container manager for persistence
pub struct ContainerManager {
    /// Path to container database
    db_path: PathBuf,
    /// Path to container files directory
    files_dir: PathBuf,
    /// Container TTL in seconds
    ttl_secs: u64,
}

impl ContainerManager {
    /// Create a new container manager
    pub fn new(config_dir: &Path) -> Result<Self> {
        Self::with_ttl(config_dir, DEFAULT_TTL_SECS)
    }

    /// Create a new container manager with custom TTL
    pub fn with_ttl(config_dir: &Path, ttl_secs: u64) -> Result<Self> {
        let db_path = config_dir.join("containers.db");
        let files_dir = config_dir.join("container_files");

        // Create files directory if needed
        std::fs::create_dir_all(&files_dir)?;

        let manager = Self {
            db_path,
            files_dir,
            ttl_secs,
        };
        manager.init_db()?;
        Ok(manager)
    }

    /// Initialize the container database
    fn init_db(&self) -> Result<()> {
        let conn = self.open_db()?;

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS containers (
                id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                skills TEXT NOT NULL,
                env_vars TEXT
            );

            CREATE TABLE IF NOT EXISTS container_files (
                container_id TEXT NOT NULL,
                file_path TEXT NOT NULL,
                content_type TEXT,
                created_at TEXT NOT NULL,
                PRIMARY KEY (container_id, file_path),
                FOREIGN KEY (container_id) REFERENCES containers(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_containers_expires
            ON containers(expires_at);

            CREATE INDEX IF NOT EXISTS idx_container_files_container
            ON container_files(container_id);
            "#,
        )
        .map_err(|e| Error::Internal(format!("Failed to create container tables: {}", e)))?;

        Ok(())
    }

    /// Open the container database
    fn open_db(&self) -> Result<Connection> {
        let conn = Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open container database: {}", e)))?;

        // Enable foreign keys
        conn.execute("PRAGMA foreign_keys = ON", [])
            .map_err(|e| Error::Internal(format!("Failed to enable foreign keys: {}", e)))?;

        Ok(conn)
    }

    /// Generate a new container ID
    fn generate_id() -> String {
        // Use UUID v7 for time-sortable IDs, falling back to v4
        let uuid = Uuid::new_v4();
        format!("{}{}", CONTAINER_ID_PREFIX, uuid.simple())
    }

    /// Get current time as ISO 8601 string
    fn now_iso() -> String {
        chrono::Utc::now().to_rfc3339()
    }

    /// Get expiry time as ISO 8601 string
    fn expiry_iso(&self) -> String {
        let expiry = chrono::Utc::now() + chrono::Duration::seconds(self.ttl_secs as i64);
        expiry.to_rfc3339()
    }

    /// Create a new container
    pub fn create(&self, skills: Vec<String>) -> Result<Container> {
        let conn = self.open_db()?;

        let id = Self::generate_id();
        let created_at = Self::now_iso();
        let expires_at = self.expiry_iso();
        let skills_json = serde_json::to_string(&skills)
            .map_err(|e| Error::Internal(format!("Failed to serialize skills: {}", e)))?;

        conn.execute(
            r#"
            INSERT INTO containers (id, created_at, expires_at, skills, env_vars)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![&id, &created_at, &expires_at, &skills_json, "{}"],
        )
        .map_err(|e| Error::Internal(format!("Failed to create container: {}", e)))?;

        // Create container files directory
        let container_dir = self.files_dir.join(&id);
        std::fs::create_dir_all(&container_dir)?;

        Ok(Container {
            id,
            created_at,
            expires_at,
            skills,
            env_vars: HashMap::new(),
        })
    }

    /// Get a container by ID
    pub fn get(&self, id: &str) -> Result<Option<Container>> {
        let conn = self.open_db()?;

        let result = conn
            .query_row(
                r#"
                SELECT id, created_at, expires_at, skills, env_vars
                FROM containers
                WHERE id = ?1 AND expires_at > ?2
                "#,
                params![id, Self::now_iso()],
                |row| {
                    let skills_json: String = row.get(3)?;
                    let env_vars_json: String = row.get(4)?;

                    let skills: Vec<String> =
                        serde_json::from_str(&skills_json).unwrap_or_default();
                    let env_vars: HashMap<String, String> =
                        serde_json::from_str(&env_vars_json).unwrap_or_default();

                    Ok(Container {
                        id: row.get(0)?,
                        created_at: row.get(1)?,
                        expires_at: row.get(2)?,
                        skills,
                        env_vars,
                    })
                },
            )
            .optional()
            .map_err(|e| Error::Internal(format!("Failed to query container: {}", e)))?;

        Ok(result)
    }

    /// Update container expiry (extend TTL on access)
    pub fn touch(&self, id: &str) -> Result<()> {
        let conn = self.open_db()?;

        let expires_at = self.expiry_iso();

        conn.execute(
            r#"
            UPDATE containers SET expires_at = ?1 WHERE id = ?2
            "#,
            params![&expires_at, id],
        )
        .map_err(|e| Error::Internal(format!("Failed to touch container: {}", e)))?;

        Ok(())
    }

    /// Update container environment variables
    pub fn set_env_vars(&self, id: &str, env_vars: &HashMap<String, String>) -> Result<()> {
        let conn = self.open_db()?;

        let env_vars_json = serde_json::to_string(env_vars)
            .map_err(|e| Error::Internal(format!("Failed to serialize env vars: {}", e)))?;

        conn.execute(
            r#"
            UPDATE containers SET env_vars = ?1 WHERE id = ?2
            "#,
            params![&env_vars_json, id],
        )
        .map_err(|e| Error::Internal(format!("Failed to update env vars: {}", e)))?;

        Ok(())
    }

    /// Delete a container
    pub fn delete(&self, id: &str) -> Result<bool> {
        let conn = self.open_db()?;

        let deleted = conn
            .execute(r#"DELETE FROM containers WHERE id = ?1"#, params![id])
            .map_err(|e| Error::Internal(format!("Failed to delete container: {}", e)))?;

        // Clean up files directory
        let container_dir = self.files_dir.join(id);
        if container_dir.exists() {
            let _ = std::fs::remove_dir_all(&container_dir);
        }

        Ok(deleted > 0)
    }

    /// Delete all expired containers
    pub fn cleanup_expired(&self) -> Result<usize> {
        let conn = self.open_db()?;

        // Get expired container IDs first
        let mut stmt = conn
            .prepare(r#"SELECT id FROM containers WHERE expires_at < ?1"#)
            .map_err(|e| Error::Internal(format!("Failed to prepare query: {}", e)))?;

        let expired_ids: Vec<String> = stmt
            .query_map(params![Self::now_iso()], |row| row.get(0))
            .map_err(|e| Error::Internal(format!("Failed to query expired containers: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| Error::Internal(format!("Failed to collect expired IDs: {}", e)))?;

        // Delete from database
        let deleted = conn
            .execute(
                r#"DELETE FROM containers WHERE expires_at < ?1"#,
                params![Self::now_iso()],
            )
            .map_err(|e| Error::Internal(format!("Failed to delete expired containers: {}", e)))?;

        // Clean up files directories
        for id in &expired_ids {
            let container_dir = self.files_dir.join(id);
            if container_dir.exists() {
                let _ = std::fs::remove_dir_all(&container_dir);
            }
        }

        Ok(deleted)
    }

    // ========== File Operations ==========

    /// Write a file to a container
    pub fn write_file(
        &self,
        container_id: &str,
        file_path: &str,
        content: &[u8],
        content_type: Option<&str>,
    ) -> Result<()> {
        // Validate container exists
        if self.get(container_id)?.is_none() {
            return Err(Error::Validation(format!(
                "Container '{}' not found or expired",
                container_id
            )));
        }

        // Write to filesystem
        let container_dir = self.files_dir.join(container_id);
        std::fs::create_dir_all(&container_dir)?;
        let full_path = crate::fsutil::safe_join(&container_dir, file_path)?;
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full_path, content)?;

        // Update database
        let conn = self.open_db()?;
        let created_at = Self::now_iso();

        conn.execute(
            r#"
            INSERT OR REPLACE INTO container_files (container_id, file_path, content_type, created_at)
            VALUES (?1, ?2, ?3, ?4)
            "#,
            params![container_id, file_path, content_type, &created_at],
        )
        .map_err(|e| Error::Internal(format!("Failed to record file: {}", e)))?;

        Ok(())
    }

    /// Read a file from a container
    pub fn read_file(&self, container_id: &str, file_path: &str) -> Result<Option<Vec<u8>>> {
        // Validate container exists
        if self.get(container_id)?.is_none() {
            return Err(Error::Validation(format!(
                "Container '{}' not found or expired",
                container_id
            )));
        }

        let container_dir = self.files_dir.join(container_id);
        if !container_dir.is_dir() {
            return Ok(None);
        }
        let full_path = crate::fsutil::safe_join(&container_dir, file_path)?;
        if full_path.is_file() {
            let content = std::fs::read(&full_path)?;
            Ok(Some(content))
        } else {
            Ok(None)
        }
    }

    /// List files in a container
    pub fn list_files(&self, container_id: &str) -> Result<Vec<ContainerFile>> {
        let conn = self.open_db()?;

        let mut stmt = conn
            .prepare(
                r#"
                SELECT container_id, file_path, content_type, created_at
                FROM container_files
                WHERE container_id = ?1
                ORDER BY file_path
                "#,
            )
            .map_err(|e| Error::Internal(format!("Failed to prepare query: {}", e)))?;

        let files = stmt
            .query_map(params![container_id], |row| {
                Ok(ContainerFile {
                    container_id: row.get(0)?,
                    file_path: row.get(1)?,
                    content_type: row.get(2)?,
                    created_at: row.get(3)?,
                    content: Vec::new(), // Don't load content by default
                })
            })
            .map_err(|e| Error::Internal(format!("Failed to query files: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| Error::Internal(format!("Failed to collect files: {}", e)))?;

        Ok(files)
    }

    /// Delete a file from a container
    pub fn delete_file(&self, container_id: &str, file_path: &str) -> Result<bool> {
        let conn = self.open_db()?;

        let deleted = conn
            .execute(
                r#"DELETE FROM container_files WHERE container_id = ?1 AND file_path = ?2"#,
                params![container_id, file_path],
            )
            .map_err(|e| Error::Internal(format!("Failed to delete file record: {}", e)))?;

        // Delete from filesystem
        let container_dir = self.files_dir.join(container_id);
        if container_dir.is_dir() {
            let full_path = crate::fsutil::safe_join(&container_dir, file_path)?;
            if full_path.is_file() {
                let _ = std::fs::remove_file(&full_path);
            }
        }

        Ok(deleted > 0)
    }

    /// Get the filesystem path for a container's working directory
    pub fn get_container_path(&self, container_id: &str) -> PathBuf {
        self.files_dir.join(container_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_create_and_get_container() {
        let dir = tempdir().unwrap();
        let manager = ContainerManager::new(dir.path()).unwrap();

        // Create container
        let container = manager
            .create(vec!["skill-a".to_string(), "skill-b".to_string()])
            .unwrap();

        assert!(container.id.starts_with(CONTAINER_ID_PREFIX));
        assert_eq!(container.skills.len(), 2);

        // Get container
        let fetched = manager.get(&container.id).unwrap().unwrap();
        assert_eq!(fetched.id, container.id);
        assert_eq!(fetched.skills, container.skills);
    }

    #[test]
    fn test_container_files() {
        let dir = tempdir().unwrap();
        let manager = ContainerManager::new(dir.path()).unwrap();

        let container = manager.create(vec![]).unwrap();

        // Write file
        manager
            .write_file(
                &container.id,
                "output.json",
                b"{\"result\": 42}",
                Some("application/json"),
            )
            .unwrap();

        // List files
        let files = manager.list_files(&container.id).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_path, "output.json");

        // Read file
        let content = manager
            .read_file(&container.id, "output.json")
            .unwrap()
            .unwrap();
        assert_eq!(content, b"{\"result\": 42}");

        // Delete file
        manager.delete_file(&container.id, "output.json").unwrap();
        let files = manager.list_files(&container.id).unwrap();
        assert_eq!(files.len(), 0);
    }

    #[test]
    fn test_container_cleanup() {
        let dir = tempdir().unwrap();
        // Create with very short TTL
        let manager = ContainerManager::with_ttl(dir.path(), 0).unwrap();

        let container = manager.create(vec![]).unwrap();

        // Wait a moment for expiry
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Container should be expired
        let fetched = manager.get(&container.id).unwrap();
        assert!(fetched.is_none());

        // Cleanup should work
        let cleaned = manager.cleanup_expired().unwrap();
        assert!(cleaned >= 1);
    }

    #[test]
    fn test_env_vars() {
        let dir = tempdir().unwrap();
        let manager = ContainerManager::new(dir.path()).unwrap();

        let container = manager.create(vec![]).unwrap();

        // Set env vars
        let mut env_vars = HashMap::new();
        env_vars.insert("API_KEY".to_string(), "secret123".to_string());
        manager.set_env_vars(&container.id, &env_vars).unwrap();

        // Get and verify
        let fetched = manager.get(&container.id).unwrap().unwrap();
        assert_eq!(
            fetched.env_vars.get("API_KEY"),
            Some(&"secret123".to_string())
        );
    }
}
