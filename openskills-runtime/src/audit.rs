//! Audit logging for skill executions
//!
//! Provides structured logging for compliance and debugging:
//! - Skill execution events with timing
//! - Success/failure tracking
//! - Optional file-based audit trail

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use tracing::info;

/// Audit log entry for a skill execution
#[derive(Debug, Clone, Serialize)]
pub struct AuditEntry {
    /// Timestamp of the event
    pub timestamp: DateTime<Utc>,
    /// Unique request ID
    pub request_id: String,
    /// Name of the skill executed
    pub skill_name: String,
    /// Skill version (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_version: Option<String>,
    /// Event type
    pub event: AuditEvent,
    /// Execution duration in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Fuel consumed (WASM instruction count)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuel_consumed: Option<u64>,
    /// Whether execution succeeded
    pub success: bool,
    /// Error message if failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Client identifier (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
}

/// Types of audit events
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEvent {
    /// Skill execution started
    ExecutionStarted,
    /// Skill execution completed
    ExecutionCompleted,
    /// Skill execution failed
    ExecutionFailed,
    /// Skill not found
    SkillNotFound,
    /// Policy denied execution
    PolicyDenied,
}

impl AuditEntry {
    /// Create a new audit entry for execution start
    pub fn execution_started(request_id: String, skill_name: String) -> Self {
        Self {
            timestamp: Utc::now(),
            request_id,
            skill_name,
            skill_version: None,
            event: AuditEvent::ExecutionStarted,
            duration_ms: None,
            fuel_consumed: None,
            success: false,
            error: None,
            client_id: None,
        }
    }

    /// Create a completed entry from a started entry
    #[allow(dead_code)]
    pub fn completed(
        mut self,
        duration_ms: u64,
        fuel_consumed: Option<u64>,
        success: bool,
        error: Option<String>,
    ) -> Self {
        self.timestamp = Utc::now();
        self.event = if success {
            AuditEvent::ExecutionCompleted
        } else {
            AuditEvent::ExecutionFailed
        };
        self.duration_ms = Some(duration_ms);
        self.fuel_consumed = fuel_consumed;
        self.success = success;
        self.error = error;
        self
    }

    /// Set skill version
    pub fn with_version(mut self, version: Option<String>) -> Self {
        self.skill_version = version;
        self
    }

    /// Set client ID
    #[allow(dead_code)]
    pub fn with_client(mut self, client_id: Option<String>) -> Self {
        self.client_id = client_id;
        self
    }
}

/// Audit logger that writes to file and/or logs
pub struct AuditLogger {
    /// File to write audit logs to
    file: Option<Mutex<File>>,
    /// Whether to also log to tracing
    log_to_tracing: bool,
}

impl AuditLogger {
    /// Create a new audit logger
    pub fn new(audit_file: Option<PathBuf>, log_to_tracing: bool) -> std::io::Result<Self> {
        let file = if let Some(path) = audit_file {
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?;
            Some(Mutex::new(file))
        } else {
            None
        };

        Ok(Self {
            file,
            log_to_tracing,
        })
    }

    /// Log an audit entry
    pub fn log(&self, entry: &AuditEntry) {
        // Serialize to JSON
        let json = match serde_json::to_string(entry) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!("Failed to serialize audit entry: {}", e);
                return;
            }
        };

        // Write to file if configured
        if let Some(ref file_mutex) = self.file {
            if let Ok(mut file) = file_mutex.lock() {
                if let Err(e) = writeln!(file, "{}", json) {
                    tracing::error!("Failed to write audit log: {}", e);
                }
            }
        }

        // Log to tracing if enabled
        if self.log_to_tracing {
            info!(
                target: "audit",
                request_id = %entry.request_id,
                skill = %entry.skill_name,
                event = ?entry.event,
                success = entry.success,
                duration_ms = entry.duration_ms,
                fuel = entry.fuel_consumed,
                "Skill execution"
            );
        }
    }
}

/// Generate a unique request ID
pub fn generate_request_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_entry_creation() {
        let entry = AuditEntry::execution_started(
            "test-123".to_string(),
            "my-skill".to_string(),
        );
        assert_eq!(entry.skill_name, "my-skill");
        assert!(!entry.success);
    }

    #[test]
    fn test_audit_entry_completion() {
        let entry = AuditEntry::execution_started(
            "test-123".to_string(),
            "my-skill".to_string(),
        );
        let completed = entry.completed(100, Some(5000), true, None);
        assert!(completed.success);
        assert_eq!(completed.duration_ms, Some(100));
    }

    #[test]
    fn test_audit_serialization() {
        let entry = AuditEntry::execution_started(
            "test-123".to_string(),
            "my-skill".to_string(),
        );
        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("my-skill"));
        assert!(json.contains("execution_started"));
    }
}
