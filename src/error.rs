//! Error types for KungFu runtime

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;

/// Result type alias for KungFu operations
pub type Result<T> = std::result::Result<T, Error>;

/// Main error type for the KungFu runtime
#[derive(Error, Debug)]
// Upload/RegistryExists variants are produced by the deferred registry-sync work.
#[allow(dead_code)]
pub enum Error {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Skill not found: {0}")]
    SkillNotFound(String),

    #[error("Skill execution failed: {0}")]
    SkillExecution(String),

    #[error("WASM runtime error: {0}")]
    WasmRuntime(String),

    #[error("Invalid skill manifest: {0}")]
    InvalidManifest(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[allow(dead_code)]
    #[error("Resource limit exceeded: {0}")]
    ResourceLimit(String),

    #[allow(dead_code)]
    #[error("Timeout: skill execution exceeded {0}ms")]
    Timeout(u64),

    #[error("Blocked by security scan: {0}")]
    Blocked(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Internal error: {0}")]
    Internal(String),

    // Management operation errors
    #[error("Skill already exists: {0}")]
    SkillExists(String),

    #[error("Invalid path: {0}")]
    InvalidPath(String),

    #[error("File too large: {0} bytes (max: {1} bytes)")]
    FileTooLarge(usize, usize),

    #[error("Invalid file type: {0}")]
    InvalidFileType(String),

    #[error("Upload error: {0}")]
    Upload(String),

    // Registry/tap errors
    #[error("GitHub API error: {0}")]
    GitHubApi(String),

    #[error("Registry not found: {0}")]
    RegistryNotFound(String),

    #[error("Registry already exists: {0}")]
    RegistryExists(String),

    #[error("HTTP request error: {0}")]
    Http(String),
}

/// API error response format
#[derive(Serialize)]
pub struct ApiError {
    pub error: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            Error::SkillNotFound(_) => (StatusCode::NOT_FOUND, "SKILL_NOT_FOUND", self.to_string()),
            Error::SkillExecution(_) => (
                StatusCode::BAD_REQUEST,
                "SKILL_EXECUTION_ERROR",
                self.to_string(),
            ),
            Error::InvalidManifest(_) => (
                StatusCode::BAD_REQUEST,
                "INVALID_MANIFEST",
                self.to_string(),
            ),
            Error::Blocked(_) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "SCAN_BLOCKED",
                self.to_string(),
            ),
            Error::Validation(_) => (
                StatusCode::BAD_REQUEST,
                "VALIDATION_ERROR",
                self.to_string(),
            ),
            Error::ResourceLimit(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                "RESOURCE_LIMIT",
                self.to_string(),
            ),
            Error::Timeout(_) => (StatusCode::GATEWAY_TIMEOUT, "TIMEOUT", self.to_string()),
            Error::Config(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "CONFIG_ERROR",
                self.to_string(),
            ),
            Error::WasmRuntime(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "WASM_RUNTIME_ERROR",
                self.to_string(),
            ),
            // Management operation errors
            Error::SkillExists(_) => (StatusCode::CONFLICT, "SKILL_EXISTS", self.to_string()),
            Error::InvalidPath(_) => (StatusCode::BAD_REQUEST, "INVALID_PATH", self.to_string()),
            Error::FileTooLarge(_, _) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "FILE_TOO_LARGE",
                self.to_string(),
            ),
            Error::InvalidFileType(_) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "INVALID_FILE_TYPE",
                self.to_string(),
            ),
            Error::Upload(_) => (StatusCode::BAD_REQUEST, "UPLOAD_ERROR", self.to_string()),
            // Registry/tap errors
            Error::GitHubApi(_) => (
                StatusCode::BAD_GATEWAY,
                "GITHUB_API_ERROR",
                self.to_string(),
            ),
            Error::RegistryNotFound(_) => (
                StatusCode::NOT_FOUND,
                "REGISTRY_NOT_FOUND",
                self.to_string(),
            ),
            Error::RegistryExists(_) => (StatusCode::CONFLICT, "REGISTRY_EXISTS", self.to_string()),
            Error::Http(_) => (StatusCode::BAD_GATEWAY, "HTTP_ERROR", self.to_string()),
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                self.to_string(),
            ),
        };

        let body = Json(ApiError {
            error: message,
            code: code.to_string(),
            details: None,
        });

        (status, body).into_response()
    }
}

/// Error type specifically for skill execution results
#[allow(dead_code)]
#[derive(Debug, Serialize)]
pub struct SkillError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub logs: Vec<String>,
}

impl SkillError {
    #[allow(dead_code)]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            logs: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub fn with_logs(mut self, logs: Vec<String>) -> Self {
        self.logs = logs;
        self
    }
}
