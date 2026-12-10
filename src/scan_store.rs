//! Persistence layer for security scan results
//!
//! Stores scan results in SQLite at ~/.kungfu/scans.db,
//! keeping full history for trend analysis.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::scan::{PatternMatch, ScanResult, SecurityIssue, UrlInfo};

/// A scan result as stored/retrieved from the database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredScanResult {
    pub id: i64,
    pub skill_name: String,
    pub skill_path: String,
    pub scan_time: String,
    pub overall_status: String,
    pub issues: Vec<SecurityIssue>,
    pub urls_found: Vec<UrlInfo>,
    pub patterns_found: Vec<PatternMatch>,
    pub summary: String,
}

/// Aggregate security summary
#[derive(Debug, Clone, Serialize)]
pub struct ScanSummary {
    pub total_skills: usize,
    pub total_scanned: usize,
    pub clean: usize,
    pub warning: usize,
    pub critical: usize,
    pub error: usize,
    pub not_scanned: usize,
}

impl ScanSummary {
    pub fn empty(total_skills: usize) -> Self {
        Self {
            total_skills,
            total_scanned: 0,
            clean: 0,
            warning: 0,
            critical: 0,
            error: 0,
            not_scanned: total_skills,
        }
    }
}

/// Persistent store for security scan results
pub struct ScanStore {
    db_path: PathBuf,
}

impl ScanStore {
    /// Create a new scan store, initializing the database
    pub fn new(config_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(config_dir)
            .map_err(|e| Error::Internal(format!("Failed to create config dir: {}", e)))?;
        let db_path = config_dir.join("scans.db");
        let store = Self { db_path };
        store.init_db()?;
        Ok(store)
    }

    fn init_db(&self) -> Result<()> {
        let conn = self.open_db()?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS scan_results (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                skill_name TEXT NOT NULL,
                skill_path TEXT NOT NULL,
                scan_time TEXT NOT NULL,
                overall_status TEXT NOT NULL,
                issues_json TEXT NOT NULL DEFAULT '[]',
                urls_json TEXT NOT NULL DEFAULT '[]',
                patterns_json TEXT NOT NULL DEFAULT '[]',
                summary TEXT NOT NULL DEFAULT ''
            );

            CREATE INDEX IF NOT EXISTS idx_scan_skill_name
            ON scan_results(skill_name);

            CREATE INDEX IF NOT EXISTS idx_scan_time
            ON scan_results(scan_time DESC);

            CREATE INDEX IF NOT EXISTS idx_scan_status
            ON scan_results(overall_status);

            CREATE INDEX IF NOT EXISTS idx_scan_skill_time
            ON scan_results(skill_name, scan_time DESC);
            "#,
        )
        .map_err(|e| Error::Internal(format!("Failed to create scan tables: {}", e)))?;

        Ok(())
    }

    fn open_db(&self) -> Result<Connection> {
        Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open scan database: {}", e)))
    }

    /// Save a scan result to the database
    pub fn save_result(&self, result: &ScanResult) -> Result<()> {
        let conn = self.open_db()?;

        let scan_time = chrono::Utc::now().to_rfc3339();
        let overall_status = format!("{}", result.overall_status);
        let issues_json = serde_json::to_string(&result.issues)
            .map_err(|e| Error::Internal(format!("JSON serialize error: {}", e)))?;
        let urls_json = serde_json::to_string(&result.urls_found)
            .map_err(|e| Error::Internal(format!("JSON serialize error: {}", e)))?;
        let patterns_json = serde_json::to_string(&result.patterns_found)
            .map_err(|e| Error::Internal(format!("JSON serialize error: {}", e)))?;

        conn.execute(
            r#"INSERT INTO scan_results
               (skill_name, skill_path, scan_time, overall_status, issues_json, urls_json, patterns_json, summary)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
            params![
                result.skill_name,
                result.skill_path.to_string_lossy().to_string(),
                scan_time,
                overall_status,
                issues_json,
                urls_json,
                patterns_json,
                result.summary,
            ],
        )
        .map_err(|e| Error::Internal(format!("Failed to save scan result: {}", e)))?;

        Ok(())
    }

    /// Get the latest scan result per skill
    pub fn get_latest_results(&self) -> Result<Vec<StoredScanResult>> {
        let conn = self.open_db()?;

        let mut stmt = conn
            .prepare(
                r#"SELECT s.id, s.skill_name, s.skill_path, s.scan_time,
                          s.overall_status, s.issues_json, s.urls_json, s.patterns_json, s.summary
                   FROM scan_results s
                   INNER JOIN (
                       SELECT skill_name, MAX(scan_time) as max_time
                       FROM scan_results
                       GROUP BY skill_name
                   ) latest ON s.skill_name = latest.skill_name AND s.scan_time = latest.max_time
                   ORDER BY s.scan_time DESC"#,
            )
            .map_err(|e| Error::Internal(format!("Query prepare error: {}", e)))?;

        let results = stmt
            .query_map([], |row| {
                let issues_json: String = row.get(5)?;
                let urls_json: String = row.get(6)?;
                let patterns_json: String = row.get(7)?;

                Ok(StoredScanResult {
                    id: row.get(0)?,
                    skill_name: row.get(1)?,
                    skill_path: row.get(2)?,
                    scan_time: row.get(3)?,
                    overall_status: row.get(4)?,
                    issues: serde_json::from_str(&issues_json).unwrap_or_default(),
                    urls_found: serde_json::from_str(&urls_json).unwrap_or_default(),
                    patterns_found: serde_json::from_str(&patterns_json).unwrap_or_default(),
                    summary: row.get(8)?,
                })
            })
            .map_err(|e| Error::Internal(format!("Query error: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(results)
    }

    /// Get all scan history for a specific skill
    pub fn get_skill_history(&self, skill_name: &str) -> Result<Vec<StoredScanResult>> {
        let conn = self.open_db()?;

        let mut stmt = conn
            .prepare(
                r#"SELECT id, skill_name, skill_path, scan_time,
                          overall_status, issues_json, urls_json, patterns_json, summary
                   FROM scan_results
                   WHERE skill_name = ?1
                   ORDER BY scan_time DESC"#,
            )
            .map_err(|e| Error::Internal(format!("Query prepare error: {}", e)))?;

        let results = stmt
            .query_map(params![skill_name], |row| {
                let issues_json: String = row.get(5)?;
                let urls_json: String = row.get(6)?;
                let patterns_json: String = row.get(7)?;

                Ok(StoredScanResult {
                    id: row.get(0)?,
                    skill_name: row.get(1)?,
                    skill_path: row.get(2)?,
                    scan_time: row.get(3)?,
                    overall_status: row.get(4)?,
                    issues: serde_json::from_str(&issues_json).unwrap_or_default(),
                    urls_found: serde_json::from_str(&urls_json).unwrap_or_default(),
                    patterns_found: serde_json::from_str(&patterns_json).unwrap_or_default(),
                    summary: row.get(8)?,
                })
            })
            .map_err(|e| Error::Internal(format!("Query error: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(results)
    }

    /// Get aggregate scan summary
    pub fn get_summary(&self, total_skills: usize) -> Result<ScanSummary> {
        let conn = self.open_db()?;

        // Count latest status per skill
        let mut stmt = conn
            .prepare(
                r#"SELECT s.overall_status, COUNT(*) as cnt
                   FROM scan_results s
                   INNER JOIN (
                       SELECT skill_name, MAX(scan_time) as max_time
                       FROM scan_results
                       GROUP BY skill_name
                   ) latest ON s.skill_name = latest.skill_name AND s.scan_time = latest.max_time
                   GROUP BY s.overall_status"#,
            )
            .map_err(|e| Error::Internal(format!("Query prepare error: {}", e)))?;

        let mut clean = 0usize;
        let mut warning = 0usize;
        let mut critical = 0usize;
        let mut error_count = 0usize;

        let rows = stmt
            .query_map([], |row| {
                let status: String = row.get(0)?;
                // COUNT(*) is never negative; SQLite hands it back as i64.
                let count = usize::try_from(row.get::<_, i64>(1)?).unwrap_or(0);
                Ok((status, count))
            })
            .map_err(|e| Error::Internal(format!("Query error: {}", e)))?;

        for row in rows.flatten() {
            match row.0.as_str() {
                "CLEAN" => clean = row.1,
                "WARNING" => warning = row.1,
                "CRITICAL" => critical = row.1,
                "ERROR" => error_count = row.1,
                _ => {}
            }
        }

        let total_scanned = clean + warning + critical + error_count;
        let not_scanned = total_skills.saturating_sub(total_scanned);

        Ok(ScanSummary {
            total_skills,
            total_scanned,
            clean,
            warning,
            critical,
            error: error_count,
            not_scanned,
        })
    }

    /// Get the N most recent scans across all skills
    #[allow(dead_code)] // scan-history query, exposed by a deferred endpoint
    pub fn get_recent_scans(&self, limit: usize) -> Result<Vec<StoredScanResult>> {
        let conn = self.open_db()?;

        let mut stmt = conn
            .prepare(
                r#"SELECT id, skill_name, skill_path, scan_time,
                          overall_status, issues_json, urls_json, patterns_json, summary
                   FROM scan_results
                   ORDER BY scan_time DESC
                   LIMIT ?1"#,
            )
            .map_err(|e| Error::Internal(format!("Query prepare error: {}", e)))?;

        let results = stmt
            .query_map(params![limit as i64], |row| {
                let issues_json: String = row.get(5)?;
                let urls_json: String = row.get(6)?;
                let patterns_json: String = row.get(7)?;

                Ok(StoredScanResult {
                    id: row.get(0)?,
                    skill_name: row.get(1)?,
                    skill_path: row.get(2)?,
                    scan_time: row.get(3)?,
                    overall_status: row.get(4)?,
                    issues: serde_json::from_str(&issues_json).unwrap_or_default(),
                    urls_found: serde_json::from_str(&urls_json).unwrap_or_default(),
                    patterns_found: serde_json::from_str(&patterns_json).unwrap_or_default(),
                    summary: row.get(8)?,
                })
            })
            .map_err(|e| Error::Internal(format!("Query error: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(results)
    }
}

impl StoredScanResult {
    /// Convert a ScanResult into a StoredScanResult (with current timestamp)
    pub fn from_scan_result(result: ScanResult) -> Self {
        Self {
            id: 0,
            skill_name: result.skill_name,
            skill_path: result.skill_path.to_string_lossy().to_string(),
            scan_time: chrono::Utc::now().to_rfc3339(),
            overall_status: format!("{}", result.overall_status),
            issues: result.issues,
            urls_found: result.urls_found,
            patterns_found: result.patterns_found,
            summary: result.summary,
        }
    }
}
