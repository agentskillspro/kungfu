//! Audit logging for enterprise compliance
//!
//! Tracks security-relevant operations like installs, scans, and publishes.
//! Also provides audit logging for server-side skill execution.

use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

use crate::error::{Error, Result};

// ============================================================================
// CLI Audit Logging (install, uninstall, scan, publish)
// ============================================================================

/// Type of auditable event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditEventType {
    Install,
    Uninstall,
    Scan,
    DeepScan,
    Publish,
    Rate,
    AuthChange,
}

impl std::fmt::Display for AuditEventType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditEventType::Install => write!(f, "install"),
            AuditEventType::Uninstall => write!(f, "uninstall"),
            AuditEventType::Scan => write!(f, "scan"),
            AuditEventType::DeepScan => write!(f, "deep_scan"),
            AuditEventType::Publish => write!(f, "publish"),
            AuditEventType::Rate => write!(f, "rate"),
            AuditEventType::AuthChange => write!(f, "auth_change"),
        }
    }
}

/// An audit log entry for CLI operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: i64,
    pub timestamp: DateTime<Utc>,
    pub event_type: String,
    pub skill_name: Option<String>,
    pub skill_version: Option<String>,
    pub registry: Option<String>,
    pub user: String,
    pub hostname: String,
    pub success: bool,
    pub details: String,
}

/// Audit logger for CLI operations
pub struct AuditLog {
    db_path: PathBuf,
}

// export_json is a serialization helper kept for the audit-export feature.
#[allow(dead_code)]
impl AuditLog {
    /// Create a new audit log
    pub fn new() -> Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| Error::Internal("Could not find home directory".into()))?;
        let db_path = home.join(".kungfu").join("audit.db");

        // Ensure directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let log = Self { db_path };
        log.init_db()?;
        Ok(log)
    }

    /// Initialize the database schema
    fn init_db(&self) -> Result<()> {
        let conn = Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open audit database: {}", e)))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS audit_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                event_type TEXT NOT NULL,
                skill_name TEXT,
                skill_version TEXT,
                registry TEXT,
                user TEXT NOT NULL,
                hostname TEXT NOT NULL,
                success INTEGER NOT NULL,
                details TEXT
            )",
            [],
        )
        .map_err(|e| Error::Internal(format!("Failed to create audit table: {}", e)))?;

        // Create index for efficient querying
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_audit_timestamp ON audit_log(timestamp)",
            [],
        )
        .map_err(|e| Error::Internal(format!("Failed to create index: {}", e)))?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_audit_skill ON audit_log(skill_name)",
            [],
        )
        .map_err(|e| Error::Internal(format!("Failed to create index: {}", e)))?;

        Ok(())
    }

    /// Log an audit event
    pub fn log(
        &self,
        event_type: AuditEventType,
        skill_name: Option<&str>,
        skill_version: Option<&str>,
        registry: Option<&str>,
        success: bool,
        details: &str,
    ) -> Result<()> {
        let conn = Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open audit database: {}", e)))?;

        let timestamp = Utc::now().to_rfc3339();
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "unknown".to_string());
        let hostname = gethostname::gethostname().to_string_lossy().to_string();

        conn.execute(
            "INSERT INTO audit_log (timestamp, event_type, skill_name, skill_version, registry, user, hostname, success, details)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                timestamp,
                event_type.to_string(),
                skill_name,
                skill_version,
                registry,
                user,
                hostname,
                success as i32,
                details,
            ],
        ).map_err(|e| Error::Internal(format!("Failed to write audit log: {}", e)))?;

        Ok(())
    }

    /// Get recent audit entries
    pub fn recent(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let conn = Connection::open(&self.db_path)
            .map_err(|e| Error::Internal(format!("Failed to open audit database: {}", e)))?;

        let mut stmt = conn.prepare(
            "SELECT id, timestamp, event_type, skill_name, skill_version, registry, user, hostname, success, details
             FROM audit_log
             ORDER BY timestamp DESC
             LIMIT ?1"
        ).map_err(|e| Error::Internal(format!("Failed to prepare query: {}", e)))?;

        let entries = stmt
            .query_map([limit], |row| {
                Ok(AuditEntry {
                    id: row.get(0)?,
                    timestamp: DateTime::parse_from_rfc3339(&row.get::<_, String>(1)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    event_type: row.get(2)?,
                    skill_name: row.get(3)?,
                    skill_version: row.get(4)?,
                    registry: row.get(5)?,
                    user: row.get(6)?,
                    hostname: row.get(7)?,
                    success: row.get::<_, i32>(8)? != 0,
                    details: row.get(9)?,
                })
            })
            .map_err(|e| Error::Internal(format!("Failed to query audit log: {}", e)))?;

        let mut result = Vec::new();
        for e in entries.flatten() {
            result.push(e);
        }

        Ok(result)
    }

    /// Export audit log to JSON
    pub fn export_json(&self, limit: Option<usize>) -> Result<String> {
        let entries = self.recent(limit.unwrap_or(1000))?;
        serde_json::to_string_pretty(&entries)
            .map_err(|e| Error::Internal(format!("Failed to serialize audit log: {}", e)))
    }
}

/// Helper function to log an install event
pub fn log_install(
    skill_name: &str,
    version: &str,
    registry: Option<&str>,
    success: bool,
    details: &str,
) {
    if let Ok(log) = AuditLog::new() {
        let _ = log.log(
            AuditEventType::Install,
            Some(skill_name),
            Some(version),
            registry,
            success,
            details,
        );
    }
}

/// Helper function to log an uninstall event
pub fn log_uninstall(skill_name: &str, success: bool, details: &str) {
    if let Ok(log) = AuditLog::new() {
        let _ = log.log(
            AuditEventType::Uninstall,
            Some(skill_name),
            None,
            None,
            success,
            details,
        );
    }
}

/// Helper function to log a scan event
pub fn log_scan(skill_name: &str, deep: bool, success: bool, details: &str) {
    if let Ok(log) = AuditLog::new() {
        let event_type = if deep {
            AuditEventType::DeepScan
        } else {
            AuditEventType::Scan
        };
        let _ = log.log(event_type, Some(skill_name), None, None, success, details);
    }
}

/// Helper function to log a publish event
pub fn log_publish(skill_name: &str, registry: Option<&str>, success: bool, details: &str) {
    if let Ok(log) = AuditLog::new() {
        let _ = log.log(
            AuditEventType::Publish,
            Some(skill_name),
            None,
            registry,
            success,
            details,
        );
    }
}

// ============================================================================
// Server Audit Logging (skill execution)
// ============================================================================

/// Server-side audit event types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditEvent {
    ExecutionSuccess,
    ExecutionFailed,
    SkillNotFound,
    PolicyDenied,
    ResourceLimitExceeded,
}

impl std::fmt::Display for AuditEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditEvent::ExecutionSuccess => write!(f, "execution_success"),
            AuditEvent::ExecutionFailed => write!(f, "execution_failed"),
            AuditEvent::SkillNotFound => write!(f, "skill_not_found"),
            AuditEvent::PolicyDenied => write!(f, "policy_denied"),
            AuditEvent::ResourceLimitExceeded => write!(f, "resource_limit_exceeded"),
        }
    }
}

/// Server-side audit entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerAuditEntry {
    pub timestamp: DateTime<Utc>,
    pub request_id: String,
    pub skill_name: String,
    pub skill_version: Option<String>,
    pub event: AuditEvent,
    pub duration_ms: Option<u64>,
    pub fuel_consumed: Option<u64>,
    pub success: bool,
    pub error: Option<String>,
    pub client_id: Option<String>,
}

/// Server-side audit logger
pub struct AuditLogger {
    entries: Arc<Mutex<Vec<ServerAuditEntry>>>,
    max_entries: usize,
}

// recent/all/clear/export_json back the audit-read API endpoints, which are
// stubbed until the logger exposes stored entries.
#[allow(dead_code)]
impl AuditLogger {
    /// Create a new audit logger
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Arc::new(Mutex::new(Vec::new())),
            max_entries,
        }
    }

    /// Log an audit entry
    pub fn log(&self, entry: &ServerAuditEntry) {
        let mut entries = self.entries.lock();
        entries.push(entry.clone());

        // Keep only the most recent entries
        if entries.len() > self.max_entries {
            entries.remove(0);
        }
    }

    /// Get recent entries
    pub fn recent(&self, limit: usize) -> Vec<ServerAuditEntry> {
        let entries = self.entries.lock();
        let start = if entries.len() > limit {
            entries.len() - limit
        } else {
            0
        };
        entries[start..].to_vec()
    }

    /// Get all entries
    pub fn all(&self) -> Vec<ServerAuditEntry> {
        self.entries.lock().clone()
    }

    /// Clear all entries
    pub fn clear(&self) {
        self.entries.lock().clear();
    }

    /// Export to JSON
    pub fn export_json(&self) -> String {
        let entries = self.entries.lock();
        serde_json::to_string_pretty(&*entries).unwrap_or_else(|_| "[]".to_string())
    }
}

/// Generate a unique request ID
pub fn generate_request_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
