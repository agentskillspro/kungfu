//! HTTP server with REST API for skill operations

use axum::{
    extract::{Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::GovernorLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tokio::signal;
use tracing::{info, warn};

// Metrics handle for Prometheus endpoint
static METRICS_HANDLE: std::sync::OnceLock<metrics_exporter_prometheus::PrometheusHandle> =
    std::sync::OnceLock::new();

use crate::audit::AuditLogger;
use crate::config::{Config, ResourceLimits};
use crate::error::{Error, Result};
use crate::registry::SkillRegistry;
use crate::runtime::WasmRuntime;
use crate::skill::{ExecuteRequest, ExecuteResult, SkillMetadata};

/// TLS configuration for HTTPS
#[derive(Clone)]
pub struct TlsConfig {
    /// Path to certificate file (PEM format)
    pub cert_path: PathBuf,
    /// Path to private key file (PEM format)
    pub key_path: PathBuf,
}

/// Rate limiting configuration
#[derive(Clone)]
pub struct RateLimitConfig {
    /// Requests per second allowed
    pub requests_per_second: u32,
    /// Burst size (max requests in a burst)
    pub burst_size: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_second: 100,
            burst_size: 50,
        }
    }
}

/// Server configuration
pub struct ServerConfig {
    pub skills_dir: PathBuf,
    pub host: String,
    pub port: u16,
    pub hot_reload: bool,
    pub config: Config,
    /// Optional TLS configuration for HTTPS
    pub tls: Option<TlsConfig>,
    /// Optional API key for authentication
    pub api_key: Option<String>,
    /// Optional rate limiting configuration
    pub rate_limit: Option<RateLimitConfig>,
    /// Enable Prometheus metrics endpoint
    pub enable_metrics: bool,
    /// Optional audit log file path
    pub audit_file: Option<PathBuf>,
}

/// Shared application state
struct AppState {
    registry: SkillRegistry,
    runtime: WasmRuntime,
    config: Config,
    /// Optional API key for authentication (None = no auth required)
    api_key: Option<String>,
    /// Audit logger
    audit: Option<Arc<AuditLogger>>,
}

/// API key authentication middleware
async fn api_key_auth(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    // If no API key configured, skip authentication
    let required_key = match &state.api_key {
        Some(key) => key,
        None => return next.run(request).await,
    };

    // Check X-API-Key header
    let provided_key = request
        .headers()
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok());

    match provided_key {
        Some(key) if key == required_key => {
            // Valid API key
            next.run(request).await
        }
        Some(_) => {
            warn!("Invalid API key provided");
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "error": "Invalid API key",
                    "code": "UNAUTHORIZED"
                })),
            )
                .into_response()
        }
        None => {
            warn!("Missing API key");
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "error": "API key required (X-API-Key header)",
                    "code": "UNAUTHORIZED"
                })),
            )
                .into_response()
        }
    }
}

/// Create a router for testing
#[cfg(any(test, feature = "test-utils"))]
#[allow(dead_code)]
pub fn create_test_router(
    skills_dir: PathBuf,
    config: Config,
) -> Result<Router> {
    let registry = SkillRegistry::new(skills_dir)?;
    let runtime = WasmRuntime::new(config.runtime.cache_size)?;

    let state = Arc::new(AppState {
        registry,
        runtime,
        config,
        api_key: None, // No auth in tests
        audit: None,   // No audit in tests
    });

    let app = Router::new()
        .route("/v1/skills", get(list_skills))
        .route("/v1/skills/execute", post(execute_skill))
        .route("/v1/skills/execute-script", post(execute_script))
        .route("/v1/skills/content", get(get_content))
        .route("/v1/skills/validate", post(validate_skill))
        .route("/health", get(health_check))
        .route("/", get(root))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    Ok(app)
}

/// Run the HTTP server
pub async fn run(server_config: ServerConfig) -> Result<()> {
    // Initialize skill registry
    let registry = if server_config.hot_reload {
        SkillRegistry::with_hot_reload(server_config.skills_dir)?
    } else {
        SkillRegistry::new(server_config.skills_dir)?
    };

    // Initialize WASM runtime
    let runtime = WasmRuntime::new(server_config.config.runtime.cache_size)?;

    // Log if auth is enabled
    let auth_enabled = server_config.api_key.is_some();
    if auth_enabled {
        info!("API key authentication enabled");
    }

    // Log if rate limiting is enabled
    let rate_limit_enabled = server_config.rate_limit.is_some();
    if rate_limit_enabled {
        let rl = server_config.rate_limit.as_ref().unwrap();
        info!(
            requests_per_second = rl.requests_per_second,
            burst_size = rl.burst_size,
            "Rate limiting enabled"
        );
    }

    // Initialize audit logger if configured
    let audit = if let Some(ref audit_path) = server_config.audit_file {
        match AuditLogger::new(Some(audit_path.clone()), true) {
            Ok(logger) => {
                info!(path = %audit_path.display(), "Audit logging enabled");
                Some(Arc::new(logger))
            }
            Err(e) => {
                warn!("Failed to create audit logger: {}", e);
                None
            }
        }
    } else {
        None
    };

    // Create shared state
    let state = Arc::new(AppState {
        registry,
        runtime,
        config: server_config.config,
        api_key: server_config.api_key,
        audit,
    });

    // Build protected API routes (require auth if API key is set)
    let mut api_routes = Router::new()
        .route("/skills", get(list_skills))
        .route("/skills/execute", post(execute_skill))
        .route("/skills/execute-script", post(execute_script))
        .route("/skills/content", get(get_content))
        .route("/skills/validate", post(validate_skill))
        .route_layer(middleware::from_fn_with_state(state.clone(), api_key_auth));

    // Apply rate limiting if configured
    if let Some(rl_config) = server_config.rate_limit {
        let governor_conf = GovernorConfigBuilder::default()
            .per_second(rl_config.requests_per_second as u64)
            .burst_size(rl_config.burst_size)
            .finish()
            .expect("Failed to create rate limiter config");

        api_routes = api_routes.layer(GovernorLayer {
            config: Arc::new(governor_conf),
        });
    }

    // Initialize Prometheus exporter if metrics enabled
    if server_config.enable_metrics {
        let builder = metrics_exporter_prometheus::PrometheusBuilder::new();
        let handle = builder
            .install_recorder()
            .expect("Failed to install Prometheus recorder");
        METRICS_HANDLE.set(handle).ok();
        info!("Prometheus metrics enabled at /metrics");
    }

    // Build router
    let mut app = Router::new()
        // Protected API v1 routes
        .nest("/v1", api_routes)
        // Public routes (health check, root)
        .route("/health", get(health_check))
        .route("/", get(root));

    // Add metrics endpoint if enabled
    if server_config.enable_metrics {
        app = app.route("/metrics", get(metrics_handler));
    }

    // Add middleware
    let app = app
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    // Bind and serve
    let addr: SocketAddr = format!("{}:{}", server_config.host, server_config.port)
        .parse()
        .map_err(|e| Error::Config(format!("Invalid address: {}", e)))?;

    // Check if TLS is configured
    if let Some(tls_config) = server_config.tls {
        // Load TLS configuration
        let rustls_config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
            &tls_config.cert_path,
            &tls_config.key_path,
        )
        .await
        .map_err(|e| Error::Config(format!("Failed to load TLS config: {}", e)))?;

        info!(address = %addr, "Server listening (HTTPS)");

        // Create graceful shutdown handle
        let handle = axum_server::Handle::new();
        let shutdown_handle = handle.clone();

        // Spawn shutdown signal handler
        tokio::spawn(async move {
            shutdown_signal().await;
            info!("Shutdown signal received, starting graceful shutdown...");
            shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(30)));
        });

        axum_server::bind_rustls(addr, rustls_config)
            .handle(handle)
            .serve(app.into_make_service())
            .await
            .map_err(|e| Error::Internal(format!("Server error: {}", e)))?;
    } else {
        // Plain HTTP
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| Error::Internal(format!("Failed to bind: {}", e)))?;

        info!(address = %addr, "Server listening (HTTP)");

        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await
            .map_err(|e| Error::Internal(format!("Server error: {}", e)))?;

        info!("Server shutdown complete");
    }

    Ok(())
}

/// Wait for a shutdown signal (SIGTERM or SIGINT)
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, initiating shutdown...");
        }
        _ = terminate => {
            info!("Received SIGTERM, initiating shutdown...");
        }
    }
}

// ============================================================================
// Route Handlers
// ============================================================================

/// Root endpoint
async fn root() -> &'static str {
    "OpenSkills Runtime - API at /v1/skills"
}

/// Health check endpoint
async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    version: String,
}

/// Prometheus metrics endpoint
async fn metrics_handler() -> String {
    match METRICS_HANDLE.get() {
        Some(handle) => handle.render(),
        None => "# Metrics not initialized".to_string(),
    }
}

/// GET /v1/skills - List available skills
async fn list_skills(State(state): State<Arc<AppState>>) -> Json<Vec<SkillMetadata>> {
    let skills = state.registry.list();
    Json(skills)
}

/// POST /v1/skills/execute - Execute a skill
async fn execute_skill(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ExecuteRequest>,
) -> std::result::Result<Json<ExecuteResult>, Error> {
    use crate::audit::{generate_request_id, AuditEntry, AuditEvent};
    use std::time::Instant;

    let request_id = generate_request_id();
    let start_time = Instant::now();

    // Get skill
    let skill = match state.registry.get(&request.skill_name) {
        Some(s) => s,
        None => {
            // Log skill not found
            if let Some(ref audit) = state.audit {
                let entry = AuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: None,
                    event: AuditEvent::SkillNotFound,
                    duration_ms: Some(start_time.elapsed().as_millis() as u64),
                    fuel_consumed: None,
                    success: false,
                    error: Some("Skill not found".to_string()),
                    client_id: None,
                };
                audit.log(&entry);
            }
            return Err(Error::SkillNotFound(request.skill_name.clone()));
        }
    };

    // Check policy
    if !state.config.policy.allow_all {
        if !state.config.policy.allowed_skills.contains(&request.skill_name) {
            // Log policy denied
            if let Some(ref audit) = state.audit {
                let entry = AuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: Some("1.0.0".to_string()),
                    event: AuditEvent::PolicyDenied,
                    duration_ms: Some(start_time.elapsed().as_millis() as u64),
                    fuel_consumed: None,
                    success: false,
                    error: Some("Skill not in allowed list".to_string()),
                    client_id: None,
                };
                audit.log(&entry);
            }
            return Err(Error::Validation(format!(
                "Skill '{}' is not in allowed list",
                request.skill_name
            )));
        }
    }

    if state.config.policy.denied_skills.contains(&request.skill_name) {
        // Log policy denied
        if let Some(ref audit) = state.audit {
            let entry = AuditEntry {
                timestamp: chrono::Utc::now(),
                request_id,
                skill_name: request.skill_name.clone(),
                skill_version: Some("1.0.0".to_string()),
                event: AuditEvent::PolicyDenied,
                duration_ms: Some(start_time.elapsed().as_millis() as u64),
                fuel_consumed: None,
                success: false,
                error: Some("Skill in denied list".to_string()),
                client_id: None,
            };
            audit.log(&entry);
        }
        return Err(Error::Validation(format!(
            "Skill '{}' is in denied list",
            request.skill_name
        )));
    }

    // Determine resource limits
    let mut limits = ResourceLimits::from_config(&state.config.runtime);

    if let Some(timeout) = request.timeout_ms {
        limits.timeout_ms = timeout.min(limits.timeout_ms);
    }

    if let Some(ref req_limits) = request.resource_limits {
        if let Some(mem) = req_limits.max_memory_mb {
            limits.max_memory = (mem as usize * 1024 * 1024).min(limits.max_memory);
        }
        if let Some(fuel) = req_limits.max_fuel {
            limits.max_fuel = fuel.min(limits.max_fuel);
        }
    }

    // Log execution started
    if let Some(ref audit) = state.audit {
        let entry = AuditEntry::execution_started(request_id.clone(), request.skill_name.clone())
            .with_version(Some("1.0.0".to_string()));
        audit.log(&entry);
    }

    // Execute skill based on runtime type
    use crate::skill::RuntimeType;
    let result = match skill.runtime_type {
        RuntimeType::Script => {
            // Claude Skills native: execute scripts directly
            let timeout = limits.timeout_ms;
            tokio::task::spawn_blocking(move || {
                crate::script::execute_script(&skill, &request.arguments, timeout)
            })
            .await
            .map_err(|e| Error::SkillExecution(format!("Script execution failed: {}", e)))?
        }
        RuntimeType::Wasm => {
            // OpenSkills sandboxed: execute in WASM runtime
            state
                .runtime
                .execute(&skill, request.arguments, limits)
                .await
        }
        RuntimeType::None => {
            // Instructions-only skill - return the instructions
            Ok(ExecuteResult::success(serde_json::json!({
                "instructions": skill.instructions,
                "message": "This skill contains instructions only, no executable code."
            })))
        }
    };

    // Log execution result
    if let Some(ref audit) = state.audit {
        let duration_ms = start_time.elapsed().as_millis() as u64;
        match &result {
            Ok(exec_result) => {
                let entry = AuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: Some("1.0.0".to_string()),
                    event: if exec_result.status == "ok" {
                        AuditEvent::ExecutionCompleted
                    } else {
                        AuditEvent::ExecutionFailed
                    },
                    duration_ms: Some(duration_ms),
                    fuel_consumed: exec_result.metadata.fuel_consumed,
                    success: exec_result.status == "ok",
                    error: exec_result.error.clone(),
                    client_id: None,
                };
                audit.log(&entry);
            }
            Err(e) => {
                let entry = AuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: Some("1.0.0".to_string()),
                    event: AuditEvent::ExecutionFailed,
                    duration_ms: Some(duration_ms),
                    fuel_consumed: None,
                    success: false,
                    error: Some(e.to_string()),
                    client_id: None,
                };
                audit.log(&entry);
            }
        }
    }

    Ok(Json(result?))
}

/// Query parameters for content endpoint
#[derive(Deserialize)]
struct ContentQuery {
    skill: String,
    #[serde(default = "default_content_path")]
    path: String,
}

fn default_content_path() -> String {
    "SKILL.md".to_string()
}

/// Request body for execute-script endpoint
#[derive(Debug, Deserialize)]
struct ExecuteScriptRequest {
    skill_name: String,
    script: String,
    #[serde(default)]
    argv: Vec<String>,
    #[serde(default)]
    env: std::collections::HashMap<String, String>,
    #[serde(default)]
    stdin: String,
}

/// Response for execute-script endpoint
#[derive(Debug, Serialize)]
struct ExecuteScriptResponse {
    status: String,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    duration_ms: u64,
}

/// Request body for validate endpoint
#[derive(Debug, Deserialize)]
struct ValidateRequest {
    /// Either path to skill directory or raw SKILL.md content
    #[serde(default)]
    skill_path: Option<String>,
    #[serde(default)]
    skill_content: Option<String>,
}

/// Response for validate endpoint
#[derive(Debug, Serialize)]
struct ValidateResponse {
    valid: bool,
    errors: Vec<ValidationError>,
    warnings: Vec<ValidationWarning>,
}

#[derive(Debug, Serialize)]
struct ValidationError {
    field: String,
    message: String,
}

#[derive(Debug, Serialize)]
struct ValidationWarning {
    field: String,
    message: String,
}

/// GET /v1/skills/content - Get skill content (SKILL.md or resources)
async fn get_content(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ContentQuery>,
) -> std::result::Result<String, Error> {
    let skill = state
        .registry
        .get(&query.skill)
        .ok_or_else(|| Error::SkillNotFound(query.skill.clone()))?;

    // Special case for SKILL.md - return instructions (markdown after frontmatter)
    if query.path == "SKILL.md" {
        return Ok(skill.instructions.clone());
    }

    // General content retrieval
    skill.get_content(&query.path)
}

/// POST /v1/skills/execute-script - Execute a specific script from a skill
async fn execute_script(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ExecuteScriptRequest>,
) -> std::result::Result<Json<ExecuteScriptResponse>, Error> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let start = Instant::now();

    // Get skill
    let skill = state
        .registry
        .get(&request.skill_name)
        .ok_or_else(|| Error::SkillNotFound(request.skill_name.clone()))?;

    // Validate script path - must be in scripts/ directory
    if !request.script.starts_with("scripts/") {
        return Err(Error::Validation(
            "Script path must start with 'scripts/'".to_string(),
        ));
    }

    // Check for path traversal
    if request.script.contains("..") {
        return Err(Error::Validation(
            "Path traversal not allowed".to_string(),
        ));
    }

    // Build full script path
    let script_path = skill.path.join(&request.script);
    if !script_path.exists() {
        return Err(Error::SkillNotFound(format!(
            "Script not found: {}",
            request.script
        )));
    }

    // Determine script type and build command
    let ext = script_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    let mut cmd = match ext {
        "py" => {
            let mut c = Command::new("python3");
            c.arg(&script_path);
            c
        }
        "sh" | "bash" => {
            let mut c = Command::new("bash");
            c.arg(&script_path);
            c
        }
        _ => {
            return Err(Error::Validation(format!(
                "Unsupported script type: {}",
                ext
            )));
        }
    };

    // Add command line arguments
    for arg in &request.argv {
        cmd.arg(arg);
    }

    // Set up environment
    cmd.current_dir(&skill.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("SKILL_NAME", &skill.manifest.name)
        .env("SKILL_PATH", skill.path.to_string_lossy().to_string());

    // Add user-provided environment variables
    for (key, value) in &request.env {
        cmd.env(key, value);
    }

    // Spawn the process
    let mut child = cmd.spawn().map_err(|e| {
        Error::SkillExecution(format!("Failed to execute script: {}", e))
    })?;

    // Write stdin if provided
    if !request.stdin.is_empty() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(request.stdin.as_bytes());
        }
    }

    // Wait for completion with timeout
    let timeout = std::time::Duration::from_millis(
        state.config.runtime.timeout_ms,
    );

    let output = match wait_for_child(&mut child, timeout) {
        Ok(output) => output,
        Err(_) => {
            let _ = child.kill();
            let duration_ms = start.elapsed().as_millis() as u64;
            return Ok(Json(ExecuteScriptResponse {
                status: "timeout".to_string(),
                stdout: String::new(),
                stderr: "Script execution timed out".to_string(),
                exit_code: None,
                duration_ms,
            }));
        }
    };

    let duration_ms = start.elapsed().as_millis() as u64;

    let status = if output.status.success() {
        "ok".to_string()
    } else {
        "error".to_string()
    };

    Ok(Json(ExecuteScriptResponse {
        status,
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        exit_code: output.status.code(),
        duration_ms,
    }))
}

/// Wait for child process with timeout
fn wait_for_child(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> std::io::Result<std::process::Output> {
    use std::io::Read;

    let start = std::time::Instant::now();

    loop {
        match child.try_wait()? {
            Some(status) => {
                let stdout = child.stdout.take().map(|mut s| {
                    let mut buf = Vec::new();
                    let _ = s.read_to_end(&mut buf);
                    buf
                }).unwrap_or_default();

                let stderr = child.stderr.take().map(|mut s| {
                    let mut buf = Vec::new();
                    let _ = s.read_to_end(&mut buf);
                    buf
                }).unwrap_or_default();

                return Ok(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            None => {
                if start.elapsed() >= timeout {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "Process timed out",
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
}

/// POST /v1/skills/validate - Validate a skill manifest
async fn validate_skill(
    Json(request): Json<ValidateRequest>,
) -> Json<ValidateResponse> {
    use crate::skill::parse_frontmatter;

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    // Get content to validate
    let content = if let Some(path) = request.skill_path {
        // Validate from file path
        let skill_md_path = std::path::Path::new(&path).join("SKILL.md");
        match std::fs::read_to_string(&skill_md_path) {
            Ok(c) => c,
            Err(e) => {
                errors.push(ValidationError {
                    field: "skill_path".to_string(),
                    message: format!("Failed to read SKILL.md: {}", e),
                });
                return Json(ValidateResponse {
                    valid: false,
                    errors,
                    warnings,
                });
            }
        }
    } else if let Some(content) = request.skill_content {
        content
    } else {
        errors.push(ValidationError {
            field: "request".to_string(),
            message: "Either skill_path or skill_content must be provided".to_string(),
        });
        return Json(ValidateResponse {
            valid: false,
            errors,
            warnings,
        });
    };

    // Parse frontmatter
    match parse_frontmatter(&content) {
        Ok((manifest, instructions)) => {
            // Additional validation checks

            // Check name format
            if manifest.name.is_empty() {
                errors.push(ValidationError {
                    field: "name".to_string(),
                    message: "Name cannot be empty".to_string(),
                });
            }

            // Check description
            if manifest.description.is_empty() {
                errors.push(ValidationError {
                    field: "description".to_string(),
                    message: "Description cannot be empty".to_string(),
                });
            }

            // Validate input_schema if present
            if !manifest.input_schema.is_null() {
                if let Some(obj) = manifest.input_schema.as_object() {
                    if obj.get("type").and_then(|t| t.as_str()) != Some("object") {
                        warnings.push(ValidationWarning {
                            field: "input_schema".to_string(),
                            message: "input_schema should have type 'object'".to_string(),
                        });
                    }
                } else {
                    warnings.push(ValidationWarning {
                        field: "input_schema".to_string(),
                        message: "input_schema should be an object".to_string(),
                    });
                }
            }

            // Check for empty instructions
            if instructions.trim().is_empty() {
                warnings.push(ValidationWarning {
                    field: "instructions".to_string(),
                    message: "SKILL.md has no instructions after frontmatter".to_string(),
                });
            }
        }
        Err(e) => {
            errors.push(ValidationError {
                field: "frontmatter".to_string(),
                message: e.to_string(),
            });
        }
    }

    Json(ValidateResponse {
        valid: errors.is_empty(),
        errors,
        warnings,
    })
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_health_check() {
        let response = health_check().await;
        assert_eq!(response.status, "healthy");
    }
}
