//! Skill version management
//!
//! Provides version tracking for skills compatible with Claude's versioning API.
//! Versions use epoch timestamps (milliseconds since Unix epoch).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};

/// A skill version entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillVersion {
    /// Skill name
    pub skill_name: String,
    /// Version identifier (epoch timestamp in milliseconds)
    pub version: String,
    /// SHA-256 hash of SKILL.md content
    pub content_hash: String,
    /// When this version was created (ISO 8601)
    pub created_at: String,
    /// Optional description of changes
    pub changelog: Option<String>,
}

/// Version manager for tracking skill versions
pub struct VersionManager {
    /// Path to version database
    db_path: PathBuf,
}

// delete_all_versions/has_versions/version_count are part of the version-store
// API not yet surfaced through the CLI/server.
#[allow(dead_code)]
impl VersionManager {
    /// Create a new version manager
    pub fn new(config_dir: &Path) -> Result<Self> {
        let db_path = config_dir.join("versions.db");
        let manager = Self { db_path };
        manager.init_db()?;
        Ok(manager)
    }

    /// Initialize the version database
    fn init_db(&self) -> Result<()> {
        let conn = self.open_db()?;

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS skill_versions (
                skill_name TEXT NOT NULL,
                version TEXT NOT NULL,
                content_hash TEXT NOT NULL,
                created_at TEXT NOT NULL,
                changelog TEXT,
                PRIMARY KEY (skill_name, version)
            );

            CREATE INDEX IF NOT EXISTS idx_versions_skill_name
            ON skill_versions(skill_name);

            CREATE INDEX IF NOT EXISTS idx_versions_created_at
            ON skill_versions(created_at DESC);
            "#,
        )
        .map_err(|e| Error::Internal(format!("Failed to create version tables: {}", e)))?;

        Ok(())
    }

    /// Open the version database
    fn open_db(&self) -> Result<Connection> {
        Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open version database: {}", e)))
    }

    /// Generate a new version identifier (epoch timestamp in milliseconds)
    pub fn generate_version() -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        now.as_millis().to_string()
    }

    /// Compute content hash for a skill
    pub fn compute_hash(content: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(content.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    /// Create a new version for a skill
    pub fn create_version(
        &self,
        skill_name: &str,
        content: &str,
        changelog: Option<&str>,
    ) -> Result<SkillVersion> {
        let conn = self.open_db()?;

        let version = Self::generate_version();
        let content_hash = Self::compute_hash(content);
        let created_at = chrono::Utc::now().to_rfc3339();

        conn.execute(
            r#"
            INSERT INTO skill_versions (skill_name, version, content_hash, created_at, changelog)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![skill_name, &version, &content_hash, &created_at, changelog],
        )
        .map_err(|e| Error::Internal(format!("Failed to create version: {}", e)))?;

        Ok(SkillVersion {
            skill_name: skill_name.to_string(),
            version,
            content_hash,
            created_at,
            changelog: changelog.map(String::from),
        })
    }

    /// Get the latest version for a skill
    pub fn get_latest(&self, skill_name: &str) -> Result<Option<SkillVersion>> {
        let conn = self.open_db()?;

        let result = conn
            .query_row(
                r#"
                SELECT skill_name, version, content_hash, created_at, changelog
                FROM skill_versions
                WHERE skill_name = ?1
                ORDER BY version DESC
                LIMIT 1
                "#,
                params![skill_name],
                |row| {
                    Ok(SkillVersion {
                        skill_name: row.get(0)?,
                        version: row.get(1)?,
                        content_hash: row.get(2)?,
                        created_at: row.get(3)?,
                        changelog: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| Error::Internal(format!("Failed to query version: {}", e)))?;

        Ok(result)
    }

    /// Get a specific version
    pub fn get_version(&self, skill_name: &str, version: &str) -> Result<Option<SkillVersion>> {
        let conn = self.open_db()?;

        // Handle "latest" alias
        if version == "latest" {
            return self.get_latest(skill_name);
        }

        let result = conn
            .query_row(
                r#"
                SELECT skill_name, version, content_hash, created_at, changelog
                FROM skill_versions
                WHERE skill_name = ?1 AND version = ?2
                "#,
                params![skill_name, version],
                |row| {
                    Ok(SkillVersion {
                        skill_name: row.get(0)?,
                        version: row.get(1)?,
                        content_hash: row.get(2)?,
                        created_at: row.get(3)?,
                        changelog: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| Error::Internal(format!("Failed to query version: {}", e)))?;

        Ok(result)
    }

    /// List all versions for a skill
    pub fn list_versions(&self, skill_name: &str) -> Result<Vec<SkillVersion>> {
        let conn = self.open_db()?;

        let mut stmt = conn
            .prepare(
                r#"
                SELECT skill_name, version, content_hash, created_at, changelog
                FROM skill_versions
                WHERE skill_name = ?1
                ORDER BY version DESC
                "#,
            )
            .map_err(|e| Error::Internal(format!("Failed to prepare query: {}", e)))?;

        let versions = stmt
            .query_map(params![skill_name], |row| {
                Ok(SkillVersion {
                    skill_name: row.get(0)?,
                    version: row.get(1)?,
                    content_hash: row.get(2)?,
                    created_at: row.get(3)?,
                    changelog: row.get(4)?,
                })
            })
            .map_err(|e| Error::Internal(format!("Failed to query versions: {}", e)))?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| Error::Internal(format!("Failed to collect versions: {}", e)))?;

        Ok(versions)
    }

    /// Delete a specific version
    pub fn delete_version(&self, skill_name: &str, version: &str) -> Result<bool> {
        let conn = self.open_db()?;

        let deleted = conn
            .execute(
                r#"
                DELETE FROM skill_versions
                WHERE skill_name = ?1 AND version = ?2
                "#,
                params![skill_name, version],
            )
            .map_err(|e| Error::Internal(format!("Failed to delete version: {}", e)))?;

        Ok(deleted > 0)
    }

    /// Delete all versions for a skill
    pub fn delete_all_versions(&self, skill_name: &str) -> Result<usize> {
        let conn = self.open_db()?;

        let deleted = conn
            .execute(
                r#"
                DELETE FROM skill_versions
                WHERE skill_name = ?1
                "#,
                params![skill_name],
            )
            .map_err(|e| Error::Internal(format!("Failed to delete versions: {}", e)))?;

        Ok(deleted)
    }

    /// Check if a skill has any versions
    pub fn has_versions(&self, skill_name: &str) -> Result<bool> {
        let conn = self.open_db()?;

        let count: i64 = conn
            .query_row(
                r#"
                SELECT COUNT(*) FROM skill_versions WHERE skill_name = ?1
                "#,
                params![skill_name],
                |row| row.get(0),
            )
            .map_err(|e| Error::Internal(format!("Failed to count versions: {}", e)))?;

        Ok(count > 0)
    }

    /// Get version count for a skill
    pub fn version_count(&self, skill_name: &str) -> Result<usize> {
        let conn = self.open_db()?;

        let count: i64 = conn
            .query_row(
                r#"
                SELECT COUNT(*) FROM skill_versions WHERE skill_name = ?1
                "#,
                params![skill_name],
                |row| row.get(0),
            )
            .map_err(|e| Error::Internal(format!("Failed to count versions: {}", e)))?;

        Ok(count as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_create_and_get_version() {
        let dir = tempdir().unwrap();
        let manager = VersionManager::new(dir.path()).unwrap();

        // Create a version
        let version = manager
            .create_version(
                "test-skill",
                "# Test Skill\nHello world",
                Some("Initial version"),
            )
            .unwrap();

        assert_eq!(version.skill_name, "test-skill");
        assert!(!version.version.is_empty());
        assert!(!version.content_hash.is_empty());

        // Get latest version
        let latest = manager.get_latest("test-skill").unwrap().unwrap();
        assert_eq!(latest.version, version.version);
    }

    #[test]
    fn test_list_versions() {
        let dir = tempdir().unwrap();
        let manager = VersionManager::new(dir.path()).unwrap();

        // Create multiple versions
        manager
            .create_version("test-skill", "v1 content", Some("v1"))
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(10));
        manager
            .create_version("test-skill", "v2 content", Some("v2"))
            .unwrap();

        let versions = manager.list_versions("test-skill").unwrap();
        assert_eq!(versions.len(), 2);

        // Should be ordered by version desc (newest first)
        assert!(versions[0].version > versions[1].version);
    }

    #[test]
    fn test_delete_version() {
        let dir = tempdir().unwrap();
        let manager = VersionManager::new(dir.path()).unwrap();

        let version = manager
            .create_version("test-skill", "content", None)
            .unwrap();

        assert!(manager.has_versions("test-skill").unwrap());

        manager
            .delete_version("test-skill", &version.version)
            .unwrap();

        assert!(!manager.has_versions("test-skill").unwrap());
    }
}
