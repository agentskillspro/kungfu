//! HTTP server with REST API for skill operations

#[cfg(feature = "embedded-ui")]
use crate::embedded_ui::{has_embedded_ui, serve_embedded_ui};
use axum::{
    extract::{Path, Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::SmartIpKeyExtractor;
use tower_governor::GovernorLayer;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

// Metrics handle for Prometheus endpoint
static METRICS_HANDLE: std::sync::OnceLock<metrics_exporter_prometheus::PrometheusHandle> =
    std::sync::OnceLock::new();

use crate::agents::{create_custom_agent, AgentInfo, AgentManager, DiscoveredSkill};
use crate::audit::{generate_request_id, AuditEvent, AuditLogger, ServerAuditEntry};
use crate::config::{Config, ResourceLimits};
use crate::container::ContainerManager;
use crate::error::{Error, Result};
use crate::pkgmgr::{InstalledSkill, PackageManager, SkillEntry};
use crate::registry::SkillRegistry;
use crate::runtime::WasmRuntime;
use crate::scan::scan_skill as security_scan_skill;
use crate::scan_store::{ScanStore, ScanSummary, StoredScanResult};
use crate::skill::{ExecuteRequest, ExecuteResult, SkillMetadata};
use crate::version::{SkillVersion, VersionManager};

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
    /// Optional directory for static files (Vue frontend)
    pub static_dir: Option<PathBuf>,
    /// Browser origins allowed to call the API; empty = same-origin only
    pub cors_origins: Vec<String>,
    /// Allow a non-loopback bind without an API key
    pub insecure_no_auth: bool,
    /// Rate-limit by X-Forwarded-For / X-Real-IP instead of the peer address
    pub trust_proxy: bool,
    /// The loaded config file, if any (registry changes are written here)
    pub config_path: Option<PathBuf>,
}

/// Shared application state
struct AppState {
    /// Take the client address from X-Forwarded-For (--trust-proxy)
    trust_proxy: bool,
    /// Config file that registry changes made in the UI are saved to
    config_path: Option<PathBuf>,
    registry: SkillRegistry,
    runtime: WasmRuntime,
    config: Config,
    /// Optional API key for authentication (None = no auth required)
    api_key: Option<String>,
    /// Audit logger
    audit: Option<Arc<AuditLogger>>,
    /// Version manager for skill versioning
    versions: Option<VersionManager>,
    /// Container manager for stateful execution
    containers: Option<ContainerManager>,
    /// Agent manager for skill directory discovery
    agents: parking_lot::RwLock<AgentManager>,
    /// Package manager for registry operations
    pkgmgr: parking_lot::RwLock<Option<PackageManager>>,
    /// Security scan store (SQLite persistence)
    scan_store: Option<ScanStore>,
}

/// Compare API keys without leaking where they differ: both sides are hashed
/// to a fixed length first, then compared with a branch-free fold.
fn keys_match(provided: &str, expected: &str) -> bool {
    use sha2::{Digest, Sha256};
    let a = Sha256::digest(provided.as_bytes());
    let b = Sha256::digest(expected.as_bytes());
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Build the CORS layer. With no origins configured there is no CORS layer at
/// all, so browsers enforce same-origin and only the bundled UI (served from
/// this server) can call the API.
fn cors_layer(origins: &[String]) -> Result<Option<CorsLayer>> {
    use axum::http::{header, HeaderName, HeaderValue, Method};

    if origins.is_empty() {
        return Ok(None);
    }
    let layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, HeaderName::from_static("x-api-key")]);
    if origins.iter().any(|o| o == "*") {
        warn!("CORS allows any origin; any web page can call this API from a browser");
        return Ok(Some(layer.allow_origin(Any)));
    }
    let values = origins
        .iter()
        .map(|o| {
            HeaderValue::from_str(o.trim_end_matches('/'))
                .map_err(|_| Error::Config(format!("invalid CORS origin: {}", o)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(layer.allow_origin(AllowOrigin::list(values))))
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
        Some(key) if keys_match(key, required_key) => {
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
pub fn create_test_router(skills_dir: PathBuf, config: Config) -> Result<Router> {
    let registry = SkillRegistry::new(skills_dir)?;
    let runtime = WasmRuntime::new(&config.runtime)?;

    let state = Arc::new(AppState {
        trust_proxy: false,
        config_path: None,
        registry,
        runtime,
        config: config.clone(),
        api_key: None,    // No auth in tests
        audit: None,      // No audit in tests
        versions: None,   // No versioning in tests
        containers: None, // No containers in tests
        agents: parking_lot::RwLock::new(AgentManager::new(config.agents.clone())),
        pkgmgr: parking_lot::RwLock::new(PackageManager::from_config(&config).ok()),
        scan_store: None,
    });

    let app = Router::new()
        .route("/v1/skills", get(list_skills))
        .route("/v1/skills/execute", post(execute_skill))
        .route("/v1/skills/execute-script", post(execute_script))
        .route("/v1/skills/content", get(get_content))
        .route("/v1/skills/validate", post(validate_skill))
        .route("/health", get(health_check))
        .route("/v1/capabilities", get(capabilities))
        .route("/", get(root))
        .with_state(state);

    Ok(app)
}

/// Run the HTTP server
pub async fn run(server_config: ServerConfig) -> Result<()> {
    let addr: SocketAddr = format!("{}:{}", server_config.host, server_config.port)
        .parse()
        .map_err(|e| Error::Config(format!("Invalid address: {}", e)))?;

    // An unauthenticated kungfu on a reachable interface lets anyone create
    // and run scripts on this host, so it has to be asked for explicitly.
    if server_config.api_key.is_none() && !addr.ip().is_loopback() {
        if server_config.insecure_no_auth {
            warn!(address = %addr, "Serving WITHOUT authentication on a non-loopback address (--insecure-no-auth)");
        } else {
            return Err(Error::Config(format!(
                "refusing to listen on {} without an API key. Set KUNGFU_API_KEY (or --api-key), \
                 or pass --insecure-no-auth if a proxy in front of kungfu already authenticates requests",
                addr
            )));
        }
    }
    let cors = cors_layer(&server_config.cors_origins)?;

    // Initialize skill registry
    let registry = if server_config.hot_reload {
        SkillRegistry::with_hot_reload(server_config.skills_dir)?
    } else {
        SkillRegistry::new(server_config.skills_dir)?
    };

    // Initialize WASM runtime
    let runtime = WasmRuntime::new(&server_config.config.runtime)?;

    if server_config.api_key.is_some() {
        info!("API key authentication enabled");
    }

    // Audit: always keep a bounded in-memory log (served at /v1/audit/recent),
    // and also append JSON lines to a file when `[audit] sink = "file"`.
    let audit = {
        let logger = AuditLogger::new(10_000);
        let logger = match (
            &server_config.config.audit.sink,
            &server_config.config.audit.path,
        ) {
            (crate::config::AuditSink::File, Some(path)) => {
                let path = crate::config::expand_tilde(path);
                info!(path = %path.display(), "Audit log file enabled");
                logger.with_file(&path)?
            }
            (crate::config::AuditSink::File, None) => {
                return Err(Error::Config(
                    "[audit] sink = \"file\" needs a path (or set KUNGFU_AUDIT_FILE)".into(),
                ))
            }
            _ => logger,
        };
        Some(Arc::new(logger))
    };

    let data_dir = crate::config::data_dir();
    std::fs::create_dir_all(&data_dir).map_err(|e| {
        Error::Config(format!(
            "cannot create data directory {}: {} (set --data-dir or KUNGFU_DATA_DIR)",
            data_dir.display(),
            e
        ))
    })?;
    info!(path = %data_dir.display(), "Data directory");

    tracing::debug!("startup: version store");
    let versions = match VersionManager::new(&data_dir) {
        Ok(vm) => Some(vm),
        Err(e) => {
            warn!("Version management disabled: {}", e);
            None
        }
    };
    tracing::debug!("startup: container store");
    let containers = match ContainerManager::new(&data_dir) {
        Ok(cm) => Some(cm),
        Err(e) => {
            warn!("Container management disabled: {}", e);
            None
        }
    };
    tracing::debug!("startup: scan store");
    let scan_store = match ScanStore::new(&data_dir) {
        Ok(ss) => Some(ss),
        Err(e) => {
            warn!("Security scan history disabled: {}", e);
            None
        }
    };

    let skills_dir_display = registry.skills_dir().display().to_string();
    let skill_count = registry.list().len();
    let auth_on = server_config.api_key.is_some();

    // Create shared state
    let config_clone = server_config.config.clone();
    let state = Arc::new(AppState {
        trust_proxy: server_config.trust_proxy,
        config_path: server_config.config_path,
        registry,
        runtime,
        config: server_config.config,
        api_key: server_config.api_key,
        audit,
        versions,
        containers,
        agents: parking_lot::RwLock::new(AgentManager::new(config_clone.agents.clone())),
        pkgmgr: parking_lot::RwLock::new(PackageManager::from_config(&config_clone).ok()),
        scan_store,
    });

    tracing::debug!("startup: installed packages");
    // Serve installed packages too (a skill in the skills directory with the
    // same name takes precedence).
    if let Some(pm) = state.pkgmgr.read().as_ref() {
        if let Ok(installed) = pm.list_installed() {
            for pkg in installed {
                if state.registry.get(&pkg.name).is_none() {
                    register_installed(&state, pm, &pkg.name, &pkg.version);
                }
            }
        }
    }

    // Build protected API routes (require auth if API key is set)
    let mut api_routes = Router::new()
        // Existing routes
        .route("/skills", get(list_skills))
        .route("/skills/prompt-xml", get(skills_prompt_xml))
        .route("/skills/execute", post(execute_skill))
        .route("/skills/execute-script", post(execute_script))
        .route("/skills/content", get(get_content))
        .route("/skills/validate", post(validate_skill))
        // Management CRUD routes
        .route("/skills", post(create_skill))
        .route("/skills/:name", get(get_skill_details))
        .route("/skills/:name", delete(delete_skill))
        .route("/skills/:name/content", put(update_skill_content))
        .route("/skills/:name/files", get(list_skill_files))
        .route("/skills/:name/files", delete(delete_skill_file))
        // Version management routes
        .route("/skills/:name/versions", get(list_skill_versions))
        .route("/skills/:name/versions", post(create_skill_version))
        .route("/skills/:name/versions/:version", get(get_skill_version))
        .route(
            "/skills/:name/versions/:version",
            delete(delete_skill_version),
        )
        // Container management routes
        .route("/containers/:id", get(get_container))
        .route("/containers/:id", delete(delete_container))
        .route("/containers/:id/files", get(list_container_files))
        .route("/containers/:id/files/*path", get(get_container_file))
        // Agent discovery routes
        .route("/agents", get(list_agents))
        .route("/agents", post(add_agent))
        .route("/agents/:name", delete(remove_agent))
        .route("/agents/:name/skills", get(list_agent_skills))
        .route("/agents/:name/scan", post(scan_agent))
        // Package management routes
        .route("/packages/installed", get(list_installed_packages))
        .route("/packages/search", get(search_packages))
        .route("/packages/install", post(install_package))
        .route("/packages/:name/uninstall", post(uninstall_package))
        .route("/packages/:name/pin", post(pin_package))
        .route("/packages/:name/unpin", post(unpin_package))
        .route("/packages/upgrade", post(upgrade_packages))
        .route(
            "/packages/:name/dependencies",
            get(get_package_dependencies),
        )
        // Registry management routes
        .route("/registries", get(list_registries))
        .route("/registries", post(add_registry_endpoint))
        .route("/registries/update", post(update_all_registries))
        .route("/registries/:name", delete(remove_registry_endpoint))
        .route("/registries/:name/update", post(update_single_registry))
        // Security scanning routes
        .route("/security/scan", post(run_security_scan))
        .route("/security/scans", get(get_scan_results))
        .route("/security/scans/:skill_name", get(get_skill_scan_history))
        .route("/security/summary", get(get_security_summary))
        .route("/security/scan-all", post(scan_all_skills))
        // Audit log routes
        .route("/audit/recent", get(get_recent_audit))
        // Dashboard stats
        .route("/dashboard/stats", get(get_dashboard_stats))
        .route_layer(middleware::from_fn_with_state(state.clone(), api_key_auth))
        .route_layer(middleware::from_fn_with_state(state.clone(), record_client));

    // Apply rate limiting if configured: `requests_per_second` sustained per
    // client IP, with bursts up to `burst_size`.
    if let Some(rl) = server_config.rate_limit {
        if rl.requests_per_second == 0 || rl.burst_size == 0 {
            return Err(Error::Config("--rate-limit must be at least 1".into()));
        }
        let period_ms = (1000 / rl.requests_per_second as u64).max(1);
        info!(
            requests_per_second = rl.requests_per_second,
            burst_size = rl.burst_size,
            "Rate limiting enabled"
        );
        if server_config.trust_proxy {
            let conf = GovernorConfigBuilder::default()
                .per_millisecond(period_ms)
                .burst_size(rl.burst_size)
                .key_extractor(SmartIpKeyExtractor)
                .finish()
                .ok_or_else(|| Error::Config("invalid rate limit settings".into()))?;
            api_routes = api_routes.layer(GovernorLayer {
                config: Arc::new(conf),
            });
        } else {
            let conf = GovernorConfigBuilder::default()
                .per_millisecond(period_ms)
                .burst_size(rl.burst_size)
                .finish()
                .ok_or_else(|| Error::Config("invalid rate limit settings".into()))?;
            api_routes = api_routes.layer(GovernorLayer {
                config: Arc::new(conf),
            });
        }
    }

    // Initialize Prometheus exporter if metrics enabled
    if server_config.enable_metrics {
        let handle = metrics_exporter_prometheus::PrometheusBuilder::new()
            .install_recorder()
            .map_err(|e| Error::Config(format!("cannot start metrics exporter: {}", e)))?;
        METRICS_HANDLE.set(handle).ok();
        info!("Prometheus metrics enabled at /metrics");
    }

    // Build router
    let mut app = Router::new()
        // Protected API v1 routes
        .nest("/v1", api_routes)
        // Public routes (health check, root, capabilities)
        .route("/health", get(health_check))
        .route("/ready", get(readiness))
        // Registered here rather than inside `api_routes` so it stays outside
        // the X-API-Key middleware: the `asp` CLI probes this before
        // it has any credentials configured, and it reveals nothing the README
        // does not.
        .route("/v1/capabilities", get(capabilities))
        .route("/", get(root));

    // Add metrics endpoint if enabled
    if server_config.enable_metrics {
        app = app.route("/metrics", get(metrics_handler));
    }

    // Serve Vue frontend - either from static directory or embedded assets
    if let Some(ref static_path) = server_config.static_dir {
        if static_path.exists() {
            // ServeDir handles static files, with index.html fallback for SPA routing
            let serve_dir = ServeDir::new(static_path)
                .not_found_service(ServeFile::new(static_path.join("index.html")));

            // Serve frontend at /ui path only (not as root fallback to avoid API conflicts)
            app = app.nest_service("/ui", serve_dir);

            info!(path = %static_path.display(), "Static file serving enabled at /ui (from directory)");
        } else {
            warn!(path = %static_path.display(), "Static directory does not exist");
        }
    } else {
        // No static directory configured: use the UI embedded at build time,
        // or a placeholder that says how to get one.
        #[cfg(feature = "embedded-ui")]
        let embedded = has_embedded_ui();
        #[cfg(not(feature = "embedded-ui"))]
        let embedded = false;

        if embedded {
            #[cfg(feature = "embedded-ui")]
            {
                app = app
                    .route("/ui", axum::routing::get(serve_embedded_ui))
                    .route("/ui/", axum::routing::get(serve_embedded_ui))
                    .route("/ui/*path", axum::routing::get(serve_embedded_ui));
            }
            info!("Web UI enabled at /ui (embedded)");
        } else {
            app = app
                .route("/ui", axum::routing::get(ui_not_bundled))
                .route("/ui/", axum::routing::get(ui_not_bundled));
            warn!("This build has no web UI; /ui returns a placeholder");
        }
    }

    // Add middleware
    let mut app = app
        .layer(middleware::from_fn(track_metrics))
        .layer(TraceLayer::new_for_http());
    if let Some(cors) = cors {
        app = app.layer(cors);
    }
    let app = app.with_state(state);
    let make_service = app.into_make_service_with_connect_info::<SocketAddr>();

    // Check if TLS is configured
    if let Some(tls_config) = server_config.tls {
        // Load TLS configuration
        // Install the process-wide crypto provider before building the
        // TLS config (no-op if something already installed one).
        // rustls 0.23.48 deprecated the ring provider because it has no
        // post-quantum key exchange. kungfu stays on ring deliberately: it is
        // the provider reqwest already links, and compiling in a second one
        // (aws-lc-rs) would make rustls unable to pick a default.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let rustls_config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
            &tls_config.cert_path,
            &tls_config.key_path,
        )
        .await
        .map_err(|e| Error::Config(format!("Failed to load TLS config: {}", e)))?;

        // Create graceful shutdown handle
        let handle = axum_server::Handle::new();
        let shutdown_handle = handle.clone();

        // Report the real address once bound (--port 0 picks one)
        let listening = handle.clone();
        tokio::spawn(async move {
            if let Some(bound) = listening.listening().await {
                info!(address = %bound, "Server listening (HTTPS)");
                print_ready_banner("https", bound, &skills_dir_display, skill_count, auth_on);
            }
        });

        // Spawn shutdown signal handler
        tokio::spawn(async move {
            shutdown_signal().await;
            info!("Shutdown signal received, starting graceful shutdown...");
            shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(30)));
        });

        axum_server::bind_rustls(addr, rustls_config)
            .handle(handle)
            .serve(make_service)
            .await
            .map_err(|e| Error::Internal(format!("Server error: {}", e)))?;
    } else {
        // Plain HTTP
        tracing::debug!("startup: binding");
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| Error::Config(format!("cannot listen on {}: {}", addr, e)))?;
        // With --port 0 the OS picks the port; report the real one.
        let addr = listener.local_addr().unwrap_or(addr);

        info!(address = %addr, "Server listening (HTTP)");
        print_ready_banner("http", addr, &skills_dir_display, skill_count, auth_on);

        axum::serve(listener, make_service)
            .with_graceful_shutdown(shutdown_signal())
            .await
            .map_err(|e| Error::Internal(format!("Server error: {}", e)))?;

        info!("Server shutdown complete");
    }

    Ok(())
}

/// Tell a person at a terminal where to go next. (Logs carry the same facts
/// for everyone else.)
fn print_ready_banner(scheme: &str, addr: SocketAddr, skills_dir: &str, skills: usize, auth: bool) {
    if !std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        return;
    }
    let host = if addr.ip().is_unspecified() {
        "localhost".to_string()
    } else {
        addr.ip().to_string()
    };
    let base = format!("{}://{}:{}", scheme, host, addr.port());
    eprintln!();
    eprintln!("  kungfu is running");
    eprintln!();
    eprintln!("  Web UI   {}/ui", base);
    eprintln!("  API      {}/v1/skills", base);
    eprintln!("  Skills   {} ({} loaded)", skills_dir, skills);
    if auth {
        eprintln!("  Auth     X-API-Key required");
    }
    eprintln!();
    eprintln!("  Press Ctrl+C to stop.");
    eprintln!();
}

/// Readiness: the skills directory and data directory are usable.
async fn readiness(State(state): State<Arc<AppState>>) -> Response {
    let skills_ok = state.registry.skills_dir().is_dir();
    let data_dir = crate::config::data_dir();
    let data_ok = std::fs::create_dir_all(&data_dir).is_ok() && data_dir.is_dir();
    let status = if skills_ok && data_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(serde_json::json!({
            "ready": status == StatusCode::OK,
            "skills_dir": skills_ok,
            "data_dir": data_ok,
            "skills": state.registry.list().len(),
        })),
    )
        .into_response()
}

/// Record request count and latency per route (a no-op unless `--metrics`
/// installed a recorder).
async fn track_metrics(request: Request, next: Next) -> Response {
    let path = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".to_owned());
    let method = request.method().to_string();
    let start = std::time::Instant::now();
    let response = next.run(request).await;
    let status = response.status().as_u16().to_string();
    metrics::counter!("kungfu_http_requests_total", "method" => method.clone(), "path" => path.clone(), "status" => status).increment(1);
    metrics::histogram!("kungfu_http_request_duration_seconds", "method" => method, "path" => path)
        .record(start.elapsed().as_secs_f64());
    response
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
    "KungFu Runtime - API at /v1/skills"
}

/// Health check endpoint
async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

/// GET /v1/capabilities - what this server can do.
///
/// The `asp` CLI talks to either this server or the AgentSkillsPro
/// API, and the two are not equivalent -- this one executes skills, that one
/// sells them. Rather than infer that from a 404, which is indistinguishable
/// from a typo or a proxy in the way, the CLI asks.
///
/// Unauthenticated on purpose: it is probed before credentials are configured,
/// and it reveals nothing the README does not.
async fn capabilities() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "core": "kungfu",
        "version": env!("CARGO_PKG_VERSION"),
        // No "purchase": there is nothing to buy on a server you own.
        "capabilities": ["search", "install", "publish", "execute"],
    }))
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

/// Placeholder for `/ui` when the binary has no web UI (built without the
/// `embedded-ui` feature, or before `web-ui/dist` existed).
async fn ui_not_bundled() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "error": "web_ui_not_bundled",
            "message": "This build does not include the web UI. Install a release build (cargo install kungfu-skills, or a binary from GitHub Releases), or from source run `npm ci && npm run build` in web-ui/ and rebuild. The API at /v1 works either way.",
        })),
    )
}

/// GET /v1/skills - List available skills (JSON format)
async fn list_skills(State(state): State<Arc<AppState>>) -> Json<Vec<SkillMetadata>> {
    let skills = state.registry.list();
    Json(skills)
}

/// Query parameters for XML prompt endpoint
#[derive(Debug, Deserialize)]
struct PromptXmlQuery {
    /// Include location paths in the output
    #[serde(default)]
    include_location: bool,
}

/// GET /v1/skills/prompt-xml - List skills in XML format for agent prompt injection
///
/// Returns skills in the Agent Skills standard XML format:
/// ```xml
/// <available_skills>
///   <skill>
///     <name>my-skill</name>
///     <description>What it does</description>
///     <location>/path/to/skill/SKILL.md</location>
///   </skill>
/// </available_skills>
/// ```
///
/// This format is recommended by agentskills.io for injecting into system prompts.
async fn skills_prompt_xml(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PromptXmlQuery>,
) -> Response {
    use axum::response::IntoResponse;

    let skills = state.registry.list();
    let loaded_skills = state.registry.list_loaded();

    let mut xml = String::from("<available_skills>\n");

    for metadata in &skills {
        xml.push_str("  <skill>\n");
        xml.push_str(&format!(
            "    <name>{}</name>\n",
            escape_xml(&metadata.name)
        ));
        xml.push_str(&format!(
            "    <description>{}</description>\n",
            escape_xml(&metadata.description)
        ));

        // Include location if requested and skill is loaded
        if params.include_location {
            if let Some(loaded) = loaded_skills
                .iter()
                .find(|s| s.manifest.name == metadata.name)
            {
                let location = loaded.path.join("SKILL.md");
                xml.push_str(&format!(
                    "    <location>{}</location>\n",
                    escape_xml(&location.display().to_string())
                ));
            }
        }

        xml.push_str("  </skill>\n");
    }

    xml.push_str("</available_skills>");

    (
        StatusCode::OK,
        [("Content-Type", "application/xml; charset=utf-8")],
        xml,
    )
        .into_response()
}

/// Escape special XML characters
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// POST /v1/skills/execute - Execute a skill
async fn execute_skill(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ExecuteRequest>,
) -> std::result::Result<Json<ExecuteResult>, Error> {
    use std::time::Instant;

    let request_id = generate_request_id();
    let start_time = Instant::now();

    // Get skill
    let skill = match state.registry.get(&request.skill_name) {
        Some(s) => s,
        None => {
            // Log skill not found
            if let Some(ref audit) = state.audit {
                let entry = ServerAuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: None,
                    event: AuditEvent::SkillNotFound,
                    duration_ms: Some(start_time.elapsed().as_millis() as u64),
                    fuel_consumed: None,
                    success: false,
                    error: Some("Skill not found".to_string()),
                    client_id: current_client(),
                };
                audit.log(&entry);
            }
            return Err(Error::SkillNotFound(request.skill_name.clone()));
        }
    };

    // Check policy
    if !check_policy(&state, &request.skill_name) {
        // Log policy denied
        if let Some(ref audit) = state.audit {
            let entry = ServerAuditEntry {
                timestamp: chrono::Utc::now(),
                request_id,
                skill_name: request.skill_name.clone(),
                skill_version: None,
                event: AuditEvent::PolicyDenied,
                duration_ms: Some(start_time.elapsed().as_millis() as u64),
                fuel_consumed: None,
                success: false,
                error: Some("Skill not in allowed list".to_string()),
                client_id: current_client(),
            };
            audit.log(&entry);
        }
        return Err(Error::Validation(format!(
            "Skill '{}' is not in allowed list",
            request.skill_name
        )));
    }

    if state
        .config
        .policy
        .denied_skills
        .contains(&request.skill_name)
    {
        // Log policy denied
        if let Some(ref audit) = state.audit {
            let entry = ServerAuditEntry {
                timestamp: chrono::Utc::now(),
                request_id,
                skill_name: request.skill_name.clone(),
                skill_version: None,
                event: AuditEvent::PolicyDenied,
                duration_ms: Some(start_time.elapsed().as_millis() as u64),
                fuel_consumed: None,
                success: false,
                error: Some("Skill in denied list".to_string()),
                client_id: current_client(),
            };
            audit.log(&entry);
        }
        return Err(Error::Validation(format!(
            "Skill '{}' is in denied list",
            request.skill_name
        )));
    }

    enforce_scan(&state, &skill.path, &request.skill_name)?;

    // Determine resource limits
    let mut limits = ResourceLimits::for_skill(&state.config.runtime, &skill);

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

    // Execute skill based on runtime type
    use crate::skill::RuntimeType;
    let result = match skill.runtime_type {
        RuntimeType::Script => {
            // Claude Skills native: execute scripts directly
            let timeout = limits.timeout_ms;
            crate::script::execute_script(&skill, &request.arguments, timeout).await
        }
        RuntimeType::Wasm => {
            // KungFu sandboxed: execute in WASM runtime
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
                let entry = ServerAuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: None,
                    event: if exec_result.status == "ok" {
                        AuditEvent::ExecutionSuccess
                    } else {
                        AuditEvent::ExecutionFailed
                    },
                    duration_ms: Some(duration_ms),
                    fuel_consumed: exec_result.metadata.fuel_consumed,
                    success: exec_result.status == "ok",
                    error: exec_result.error.clone(),
                    client_id: current_client(),
                };
                audit.log(&entry);
            }
            Err(e) => {
                let entry = ServerAuditEntry {
                    timestamp: chrono::Utc::now(),
                    request_id,
                    skill_name: request.skill_name.clone(),
                    skill_version: None,
                    event: AuditEvent::ExecutionFailed,
                    duration_ms: Some(duration_ms),
                    fuel_consumed: None,
                    success: false,
                    error: Some(e.to_string()),
                    client_id: current_client(),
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
    /// Return SKILL.md as stored (frontmatter included) instead of just the
    /// instructions. The editor needs this; agents want the default.
    #[serde(default)]
    raw: bool,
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
    if query.path == "SKILL.md" && !query.raw {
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
    use crate::skill::ScriptType;

    let skill = state
        .registry
        .get(&request.skill_name)
        .ok_or_else(|| Error::SkillNotFound(request.skill_name.clone()))?;

    if !request.script.starts_with("scripts/") {
        return Err(Error::Validation(
            "Script path must start with 'scripts/'".to_string(),
        ));
    }
    let script_path = crate::fsutil::safe_join(&skill.path, &request.script)?;
    if !script_path.is_file() {
        return Err(Error::SkillNotFound(format!(
            "Script not found: {}",
            request.script
        )));
    }
    let script_type = match script_path.extension().and_then(|e| e.to_str()) {
        Some("py") => ScriptType::Python,
        Some("sh") | Some("bash") => ScriptType::Bash,
        other => {
            return Err(Error::Validation(format!(
                "Unsupported script type: {}",
                other.unwrap_or("")
            )))
        }
    };

    if !check_policy(&state, &request.skill_name) {
        return Err(Error::Validation(format!(
            "Skill '{}' is not allowed by policy",
            request.skill_name
        )));
    }
    enforce_scan(&state, &skill.path, &request.skill_name)?;

    let mut env: Vec<(String, String)> = request.env.into_iter().collect();
    env.sort();
    let mut trusted = vec![
        ("SKILL_NAME".to_string(), skill.manifest.name.clone()),
        (
            "SKILL_PATH".to_string(),
            skill.path.to_string_lossy().into_owned(),
        ),
    ];
    for (key, _) in &env {
        crate::script::check_env_name(key)?;
    }
    trusted.extend(env);

    let output = crate::script::run_script(
        &skill.path,
        &request.script,
        script_type,
        &request.argv,
        request.stdin.as_bytes(),
        &trusted,
        std::time::Duration::from_millis(state.config.runtime.timeout_ms),
    )
    .await?;

    let status = if output.timed_out {
        "timeout"
    } else if output.success {
        "ok"
    } else {
        "error"
    };

    audit(
        &state,
        &request.skill_name,
        AuditEvent::ScriptExecuted,
        Some(output.duration_ms),
        output.success,
        (!output.success).then(|| format!("{} (exit {:?})", request.script, output.exit_code)),
    );
    metrics::counter!("kungfu_script_executions_total", "status" => status).increment(1);

    Ok(Json(ExecuteScriptResponse {
        status: status.to_string(),
        stdout: output.stdout,
        stderr: output.stderr,
        exit_code: output.exit_code,
        duration_ms: output.duration_ms,
    }))
}

/// Whether the `[policy]` allow/deny lists permit running `skill_name`.
fn check_policy(state: &AppState, skill_name: &str) -> bool {
    let policy = &state.config.policy;
    if policy.denied_skills.iter().any(|s| s == skill_name) {
        return false;
    }
    // With allow_all = false only listed skills run (an empty list runs none)
    policy.allow_all || policy.allowed_skills.iter().any(|s| s == skill_name)
}

tokio::task_local! {
    /// The calling client's address for the request being handled, so audit
    /// entries can say where a run or change came from.
    static CLIENT_ADDR: String;
}

fn current_client() -> Option<String> {
    CLIENT_ADDR.try_with(|c| c.clone()).ok()
}

/// Remember the client address (the peer, or X-Forwarded-For's first hop
/// with --trust-proxy) for the rest of the request.
async fn record_client(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    let forwarded = state.trust_proxy.then(|| {
        request
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(|v| v.trim().to_string())
    });
    let client = forwarded.flatten().or(peer).unwrap_or_default();
    CLIENT_ADDR.scope(client, next.run(request)).await
}

/// Record a server audit entry (no-op if auditing is off).
fn audit(
    state: &AppState,
    skill_name: &str,
    event: AuditEvent,
    duration_ms: Option<u64>,
    success: bool,
    error: Option<String>,
) {
    if let Some(audit) = &state.audit {
        audit.log(&ServerAuditEntry {
            timestamp: chrono::Utc::now(),
            request_id: generate_request_id(),
            skill_name: skill_name.to_string(),
            skill_version: None,
            event,
            duration_ms,
            fuel_consumed: None,
            success,
            error,
            client_id: current_client(),
        });
    }
}

/// Apply `[scan] enforce`: with "block", refuse skills whose scan has a
/// Critical finding. With "warn" the scan result is only recorded.
fn enforce_scan(state: &AppState, dir: &std::path::Path, skill_name: &str) -> Result<()> {
    use crate::config::ScanEnforce;
    use crate::scan::SecurityStatus;

    let mode = state.config.scan.enforce;
    if mode == ScanEnforce::Off {
        return Ok(());
    }
    let mut result = security_scan_skill(dir)?;
    result.skill_name = skill_name.to_string();
    let critical = result.overall_status == SecurityStatus::Critical;
    metrics::counter!("kungfu_scans_total", "status" => result.overall_status.to_string())
        .increment(1);
    if let Some(store) = &state.scan_store {
        if let Err(e) = store.save_result(&result) {
            warn!("Failed to store scan result: {}", e);
        }
    }
    if critical && mode == ScanEnforce::Block {
        audit(
            state,
            skill_name,
            AuditEvent::ScanBlocked,
            None,
            false,
            Some(result.summary.clone()),
        );
        return Err(Error::Blocked(format!(
            "{}: {} Scan enforcement is \"block\"; fix the findings or change [scan] enforce.",
            skill_name, result.summary
        )));
    }
    Ok(())
}

/// POST /v1/skills/validate - Validate a skill manifest
async fn validate_skill(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ValidateRequest>,
) -> std::result::Result<Json<ValidateResponse>, Error> {
    use crate::skill::parse_frontmatter;

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    // Get content to validate
    let content = if let Some(path) = request.skill_path {
        // Only skills under the served skills directory can be read.
        let skill_dir = resolve_in_skills_dir(&state, &path)?;
        let skill_md_path = skill_dir.join("SKILL.md");
        match std::fs::read_to_string(&skill_md_path) {
            Ok(c) => c,
            Err(e) => {
                errors.push(ValidationError {
                    field: "skill_path".to_string(),
                    message: format!("Failed to read SKILL.md: {}", e),
                });
                return Ok(Json(ValidateResponse {
                    valid: false,
                    errors,
                    warnings,
                }));
            }
        }
    } else if let Some(content) = request.skill_content {
        content
    } else {
        errors.push(ValidationError {
            field: "request".to_string(),
            message: "Either skill_path or skill_content must be provided".to_string(),
        });
        return Ok(Json(ValidateResponse {
            valid: false,
            errors,
            warnings,
        }));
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

    Ok(Json(ValidateResponse {
        valid: errors.is_empty(),
        errors,
        warnings,
    }))
}

/// Resolve a client-supplied skill path (a name/relative path, or an absolute
/// path) and require it to be inside the served skills directory.
fn resolve_in_skills_dir(state: &AppState, path: &str) -> Result<PathBuf> {
    let root = state.registry.skills_dir();
    let candidate = std::path::Path::new(path);
    if candidate.is_absolute() {
        let resolved = candidate
            .canonicalize()
            .map_err(|_| Error::Validation(format!("skill_path not found: {}", path)))?;
        if !resolved.starts_with(root.canonicalize()?) {
            return Err(Error::Validation(
                "skill_path must be inside the server's skills directory".into(),
            ));
        }
        Ok(resolved)
    } else {
        crate::fsutil::safe_join(root, path)
    }
}

// ============================================================================
// Management CRUD Handlers
// ============================================================================

/// A file to be created with the skill
#[derive(Debug, Deserialize)]
struct SkillFile {
    path: String,
    content: String,
}

/// Request body for creating a new skill
#[derive(Debug, Deserialize)]
struct CreateSkillRequest {
    name: String,
    description: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    input_schema: serde_json::Value,
    #[serde(default)]
    output_schema: Option<serde_json::Value>,
    #[serde(default)]
    instructions: String,
    /// Additional files to create (scripts, resources, etc.)
    #[serde(default)]
    files: Vec<SkillFile>,
    /// Execution configuration
    #[serde(default)]
    execution: Option<ExecutionConfig>,
}

/// Execution configuration for skill.json
#[derive(Debug, Deserialize, Serialize)]
struct ExecutionConfig {
    #[serde(rename = "type")]
    exec_type: String,
    #[serde(default)]
    command: Vec<String>,
    #[serde(default = "default_timeout")]
    timeout_ms: u64,
}

fn default_timeout() -> u64 {
    30000
}

/// Response for skill creation
#[derive(Debug, Serialize)]
struct CreateSkillResponse {
    name: String,
    path: String,
    created: bool,
    files_created: usize,
}

/// POST /v1/skills - Create a new skill
async fn create_skill(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateSkillRequest>,
) -> std::result::Result<Json<CreateSkillResponse>, Error> {
    use crate::management::{generate_skill_md, validate_skill_name, validate_skill_path};

    // Validate skill name
    validate_skill_name(&request.name)?;

    // Check if skill already exists
    if state.registry.exists(&request.name) {
        return Err(Error::SkillExists(request.name.clone()));
    }

    // Validate all file paths before creating anything
    for file in &request.files {
        validate_skill_path(&file.path)?;
    }

    // Create skill directory
    let skill_dir = crate::fsutil::safe_join(state.registry.skills_dir(), &request.name)?;
    std::fs::create_dir_all(&skill_dir)?;
    std::fs::create_dir_all(skill_dir.join("scripts"))?;

    let mut files_created = 1; // SKILL.md

    // Generate and write SKILL.md
    let skill_md_content = generate_skill_md(
        &request.name,
        &request.description,
        request.version.as_deref(),
        Some(&request.input_schema),
        request.output_schema.as_ref(),
        &request.instructions,
    );
    std::fs::write(skill_dir.join("SKILL.md"), &skill_md_content)?;

    // Write skill.json if execution config is provided
    if let Some(ref exec_config) = request.execution {
        let skill_json = serde_json::json!({
            "version": 1,
            "name": request.name,
            "description": request.description,
            "input_schema": request.input_schema,
            "output_schema": request.output_schema,
            "execution": {
                "type": exec_config.exec_type,
                "command": exec_config.command,
                "timeout_ms": exec_config.timeout_ms
            }
        });
        let skill_json_content = serde_json::to_string_pretty(&skill_json)
            .map_err(|e| Error::Internal(format!("Failed to serialize skill.json: {}", e)))?;
        std::fs::write(skill_dir.join("skill.json"), skill_json_content)?;
        files_created += 1;
    }

    // Write additional files (scripts, resources, etc.)
    for file in &request.files {
        let file_path = crate::fsutil::safe_join(&skill_dir, &file.path)?;

        // Create parent directories if needed
        if let Some(parent) = file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::write(&file_path, &file.content)?;

        // Set executable permissions for scripts (Unix only)
        #[cfg(unix)]
        if file.path.starts_with("scripts/") {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&file_path)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&file_path, perms)?;
        }

        files_created += 1;
    }

    if let Err(e) = enforce_scan(&state, &skill_dir, &request.name) {
        let _ = std::fs::remove_dir_all(&skill_dir);
        return Err(e);
    }

    // Load and register the new skill
    state.registry.load_and_add(&skill_dir)?;
    audit(
        &state,
        &request.name,
        AuditEvent::SkillCreated,
        None,
        true,
        None,
    );

    info!(skill = %request.name, files = files_created, "Created new skill");

    Ok(Json(CreateSkillResponse {
        name: request.name,
        path: skill_dir.to_string_lossy().to_string(),
        created: true,
        files_created,
    }))
}

/// Response for skill details
#[derive(Debug, Serialize)]
struct SkillDetailsResponse {
    name: String,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    path: String,
    runtime_type: String,
    input_schema: serde_json::Value,
    output_schema: Option<serde_json::Value>,
    instructions: String,
    files: Vec<crate::management::FileInfo>,
}

/// GET /v1/skills/{name} - Get detailed skill information
async fn get_skill_details(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<SkillDetailsResponse>, Error> {
    use crate::management::list_skill_files;
    use crate::skill::RuntimeType;

    let skill = state
        .registry
        .get(&name)
        .ok_or_else(|| Error::SkillNotFound(name.clone()))?;

    let files = list_skill_files(&skill.path)?;

    let runtime_type = match skill.runtime_type {
        RuntimeType::Script => "script",
        RuntimeType::Wasm => "wasm",
        RuntimeType::None => "none",
    };

    Ok(Json(SkillDetailsResponse {
        name: skill.manifest.name.clone(),
        description: skill.manifest.description.clone(),
        version: skill.manifest.declared_version(),
        path: skill.path.to_string_lossy().to_string(),
        runtime_type: runtime_type.to_string(),
        input_schema: skill.manifest.input_schema.clone(),
        output_schema: skill.manifest.output_schema.clone(),
        instructions: skill.instructions.clone(),
        files,
    }))
}

/// Response for skill deletion
#[derive(Debug, Serialize)]
struct DeleteSkillResponse {
    name: String,
    deleted: bool,
    files_removed: usize,
}

/// DELETE /v1/skills/{name} - Delete a skill
async fn delete_skill(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<DeleteSkillResponse>, Error> {
    use crate::management::count_files_recursive;

    // Get skill and verify it exists
    let skill = state.registry.remove(&name)?;

    // Safety check: ensure path is within skills_dir
    let canonical_skill = skill.path.canonicalize()?;
    let canonical_skills = state.registry.skills_dir().canonicalize()?;

    if !canonical_skill.starts_with(&canonical_skills) {
        return Err(Error::InvalidPath(
            "Skill path outside skills directory".into(),
        ));
    }

    // Count and remove files
    let files_count = count_files_recursive(&canonical_skill)?;
    std::fs::remove_dir_all(&canonical_skill)?;

    audit(&state, &name, AuditEvent::SkillDeleted, None, true, None);
    info!(skill = %name, files = files_count, "Deleted skill");

    Ok(Json(DeleteSkillResponse {
        name,
        deleted: true,
        files_removed: files_count,
    }))
}

/// Request body for updating skill content
#[derive(Debug, Deserialize)]
struct UpdateContentRequest {
    path: String,
    content: String,
}

/// Response for content update
#[derive(Debug, Serialize)]
struct UpdateContentResponse {
    path: String,
    updated: bool,
    bytes_written: usize,
}

/// PUT /v1/skills/{name}/content - Update a file within a skill
async fn update_skill_content(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(request): Json<UpdateContentRequest>,
) -> std::result::Result<Json<UpdateContentResponse>, Error> {
    use crate::management::{validate_file_content, validate_skill_path};

    // Get skill
    let skill = state
        .registry
        .get(&name)
        .ok_or_else(|| Error::SkillNotFound(name.clone()))?;

    // Validate path
    validate_skill_path(&request.path)?;

    // Validate content
    validate_file_content(&request.path, request.content.as_bytes())?;

    // If updating SKILL.md, validate frontmatter
    if request.path == "SKILL.md" {
        use crate::skill::parse_frontmatter;
        parse_frontmatter(&request.content)?;
    }

    // Resolve full path and create parent directories
    let file_path = crate::fsutil::safe_join(&skill.path, &request.path)?;
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Write content, keeping the old version in case the scan blocks it
    let previous = std::fs::read(&file_path).ok();
    let bytes = request.content.len();
    std::fs::write(&file_path, &request.content)?;
    if let Err(e) = enforce_scan(&state, &skill.path, &name) {
        match previous {
            Some(old) => std::fs::write(&file_path, old)?,
            None => std::fs::remove_file(&file_path)?,
        }
        return Err(e);
    }
    audit(
        &state,
        &name,
        AuditEvent::SkillUpdated,
        None,
        true,
        Some(request.path.clone()),
    );

    // Set executable permissions for scripts (Unix only)
    #[cfg(unix)]
    if request.path.starts_with("scripts/") {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&file_path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&file_path, perms)?;
    }

    // Trigger registry reload
    state.registry.force_reload(&name)?;

    info!(skill = %name, path = %request.path, bytes = bytes, "Updated skill content");

    Ok(Json(UpdateContentResponse {
        path: request.path,
        updated: true,
        bytes_written: bytes,
    }))
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

/// DELETE /v1/skills/{name}/files?path=... - Delete one file from a skill
async fn delete_skill_file(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(query): Query<FileQuery>,
) -> std::result::Result<Json<serde_json::Value>, Error> {
    let skill = state
        .registry
        .get(&name)
        .ok_or_else(|| Error::SkillNotFound(name.clone()))?;
    if query.path.trim_start_matches("./") == "SKILL.md" {
        return Err(Error::Validation(
            "SKILL.md can't be deleted; delete the skill instead".into(),
        ));
    }
    let file_path = crate::fsutil::safe_join(&skill.path, &query.path)?;
    if !file_path.is_file() {
        return Err(Error::SkillNotFound(format!("{}: {}", name, query.path)));
    }
    std::fs::remove_file(&file_path)?;
    state.registry.force_reload(&name)?;
    audit(
        &state,
        &name,
        AuditEvent::SkillUpdated,
        None,
        true,
        Some(format!("deleted {}", query.path)),
    );
    Ok(Json(serde_json::json!({ "deleted": query.path })))
}

/// GET /v1/skills/{name}/files - List all files in a skill
async fn list_skill_files(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<Vec<crate::management::FileInfo>>, Error> {
    use crate::management::list_skill_files as list_files;

    let skill = state
        .registry
        .get(&name)
        .ok_or_else(|| Error::SkillNotFound(name.clone()))?;

    let files = list_files(&skill.path)?;

    Ok(Json(files))
}

// ============================================================================
// Version Management Handlers
// ============================================================================

/// Request body for creating a version
#[derive(Debug, Deserialize)]
struct CreateVersionRequest {
    /// Optional changelog/description for this version
    changelog: Option<String>,
}

/// Response for version operations
#[derive(Debug, Serialize)]
struct VersionResponse {
    skill_name: String,
    version: String,
    content_hash: String,
    created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    changelog: Option<String>,
}

impl From<SkillVersion> for VersionResponse {
    fn from(v: SkillVersion) -> Self {
        Self {
            skill_name: v.skill_name,
            version: v.version,
            content_hash: v.content_hash,
            created_at: v.created_at,
            changelog: v.changelog,
        }
    }
}

/// GET /v1/skills/{name}/versions - List all versions for a skill
async fn list_skill_versions(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<Vec<VersionResponse>>, Error> {
    // Check skill exists
    if !state.registry.exists(&name) {
        return Err(Error::SkillNotFound(name));
    }

    let versions = match &state.versions {
        Some(vm) => vm
            .list_versions(&name)?
            .into_iter()
            .map(VersionResponse::from)
            .collect(),
        None => vec![],
    };

    Ok(Json(versions))
}

/// POST /v1/skills/{name}/versions - Create a new version for a skill
async fn create_skill_version(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(request): Json<CreateVersionRequest>,
) -> std::result::Result<Json<VersionResponse>, Error> {
    // Get skill and its content
    let skill = state
        .registry
        .get(&name)
        .ok_or_else(|| Error::SkillNotFound(name.clone()))?;

    // Read SKILL.md content
    let skill_md_path = skill.path.join("SKILL.md");
    let content = std::fs::read_to_string(&skill_md_path)?;

    let vm = state
        .versions
        .as_ref()
        .ok_or_else(|| Error::Internal("Version management not available".to_string()))?;

    let version = vm.create_version(&name, &content, request.changelog.as_deref())?;

    info!(skill = %name, version = %version.version, "Created skill version");

    Ok(Json(VersionResponse::from(version)))
}

/// Path parameters for version-specific routes
#[derive(Debug, Deserialize)]
struct VersionPath {
    name: String,
    version: String,
}

/// GET /v1/skills/{name}/versions/{version} - Get a specific version
async fn get_skill_version(
    State(state): State<Arc<AppState>>,
    Path(params): Path<VersionPath>,
) -> std::result::Result<Json<VersionResponse>, Error> {
    // Check skill exists
    if !state.registry.exists(&params.name) {
        return Err(Error::SkillNotFound(params.name.clone()));
    }

    let vm = state
        .versions
        .as_ref()
        .ok_or_else(|| Error::Internal("Version management not available".to_string()))?;

    let version = vm
        .get_version(&params.name, &params.version)?
        .ok_or_else(|| {
            Error::Validation(format!(
                "Version '{}' not found for skill '{}'",
                params.version, params.name
            ))
        })?;

    Ok(Json(VersionResponse::from(version)))
}

/// DELETE /v1/skills/{name}/versions/{version} - Delete a specific version
async fn delete_skill_version(
    State(state): State<Arc<AppState>>,
    Path(params): Path<VersionPath>,
) -> std::result::Result<Json<serde_json::Value>, Error> {
    // Check skill exists
    if !state.registry.exists(&params.name) {
        return Err(Error::SkillNotFound(params.name.clone()));
    }

    let vm = state
        .versions
        .as_ref()
        .ok_or_else(|| Error::Internal("Version management not available".to_string()))?;

    let deleted = vm.delete_version(&params.name, &params.version)?;

    if deleted {
        info!(skill = %params.name, version = %params.version, "Deleted skill version");
        Ok(Json(serde_json::json!({
            "deleted": true,
            "skill_name": params.name,
            "version": params.version
        })))
    } else {
        Err(Error::Validation(format!(
            "Version '{}' not found for skill '{}'",
            params.version, params.name
        )))
    }
}

// ============================================================================
// Container Management Handlers
// ============================================================================

/// Container info response
#[derive(Debug, Serialize)]
struct ContainerInfoResponse {
    id: String,
    created_at: String,
    expires_at: String,
    skills: Vec<String>,
}

/// GET /v1/containers/{id} - Get container info
async fn get_container(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> std::result::Result<Json<ContainerInfoResponse>, Error> {
    let cm = state
        .containers
        .as_ref()
        .ok_or_else(|| Error::Internal("Container management not available".to_string()))?;

    let container = cm
        .get(&id)?
        .ok_or_else(|| Error::Validation(format!("Container '{}' not found or expired", id)))?;

    Ok(Json(ContainerInfoResponse {
        id: container.id,
        created_at: container.created_at,
        expires_at: container.expires_at,
        skills: container.skills,
    }))
}

/// DELETE /v1/containers/{id} - Delete a container
async fn delete_container(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, Error> {
    let cm = state
        .containers
        .as_ref()
        .ok_or_else(|| Error::Internal("Container management not available".to_string()))?;

    let deleted = cm.delete(&id)?;

    if deleted {
        info!(container = %id, "Deleted container");
        Ok(Json(serde_json::json!({
            "deleted": true,
            "container_id": id
        })))
    } else {
        Err(Error::Validation(format!(
            "Container '{}' not found or already expired",
            id
        )))
    }
}

/// Container file info response
#[derive(Debug, Serialize)]
struct ContainerFileInfo {
    file_path: String,
    content_type: Option<String>,
    created_at: String,
}

/// GET /v1/containers/{id}/files - List files in a container
async fn list_container_files(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> std::result::Result<Json<Vec<ContainerFileInfo>>, Error> {
    let cm = state
        .containers
        .as_ref()
        .ok_or_else(|| Error::Internal("Container management not available".to_string()))?;

    // Verify container exists
    cm.get(&id)?
        .ok_or_else(|| Error::Validation(format!("Container '{}' not found or expired", id)))?;

    let files = cm.list_files(&id)?;

    Ok(Json(
        files
            .into_iter()
            .map(|f| ContainerFileInfo {
                file_path: f.file_path,
                content_type: f.content_type,
                created_at: f.created_at,
            })
            .collect(),
    ))
}

/// GET /v1/containers/{id}/files/{path} - Get a file from a container
async fn get_container_file(
    State(state): State<Arc<AppState>>,
    Path((id, path)): Path<(String, String)>,
) -> std::result::Result<Response, Error> {
    use axum::body::Body;
    use axum::response::IntoResponse;

    let cm = state
        .containers
        .as_ref()
        .ok_or_else(|| Error::Internal("Container management not available".to_string()))?;

    // Verify container exists
    cm.get(&id)?
        .ok_or_else(|| Error::Validation(format!("Container '{}' not found or expired", id)))?;

    let content = cm.read_file(&id, &path)?.ok_or_else(|| {
        Error::Validation(format!("File '{}' not found in container '{}'", path, id))
    })?;

    // Guess content type from extension
    let content_type = match path.rsplit('.').next() {
        Some("json") => "application/json",
        Some("txt") => "text/plain",
        Some("html") => "text/html",
        Some("csv") => "text/csv",
        Some("xml") => "application/xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    };

    Ok((
        StatusCode::OK,
        [("Content-Type", content_type)],
        Body::from(content),
    )
        .into_response())
}

// ============================================================================
// Agent Discovery API
// ============================================================================

/// List all configured agent directories
async fn list_agents(State(state): State<Arc<AppState>>) -> Json<AgentsResponse> {
    let agents = state.agents.read();
    let agent_list = agents.list_agents();
    Json(AgentsResponse { agents: agent_list })
}

#[derive(Serialize)]
struct AgentsResponse {
    agents: Vec<AgentInfo>,
}

/// Request to add a new agent directory
#[derive(Deserialize)]
struct AddAgentRequest {
    name: String,
    skills_dir: String,
    #[serde(default)]
    #[allow(dead_code)] // API field; consumed once agent typing is implemented
    agent_type: Option<String>,
}

/// Add a new agent directory
async fn add_agent(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AddAgentRequest>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let mut agents = state.agents.write();

    let agent = create_custom_agent(&req.name, &req.skills_dir);

    agents.add_agent(agent).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(
        serde_json::json!({ "success": true, "name": req.name }),
    ))
}

/// Remove an agent directory
async fn remove_agent(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let mut agents = state.agents.write();

    agents.remove_agent(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

/// List skills in an agent directory
async fn list_agent_skills(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<AgentSkillsResponse>, (StatusCode, Json<serde_json::Value>)> {
    let agents = state.agents.read();

    let skills = agents.scan_agent(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(AgentSkillsResponse { skills }))
}

#[derive(Serialize)]
struct AgentSkillsResponse {
    skills: Vec<DiscoveredSkill>,
}

/// Trigger a re-scan of an agent directory
async fn scan_agent(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<AgentSkillsResponse>, (StatusCode, Json<serde_json::Value>)> {
    // Same as list_agent_skills - both scan the directory
    list_agent_skills(State(state), Path(name)).await
}

// ============================================================================
// Package Management API
// ============================================================================

/// List installed packages
async fn list_installed_packages(
    State(state): State<Arc<AppState>>,
) -> std::result::Result<Json<InstalledPackagesResponse>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    let installed = pkgmgr.list_installed().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(InstalledPackagesResponse {
        packages: installed,
    }))
}

#[derive(Serialize)]
struct InstalledPackagesResponse {
    packages: Vec<InstalledSkill>,
}

/// Search packages query
#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default)]
    #[allow(dead_code)] // API field; consumed once verified search is wired
    verified_only: Option<bool>,
}

/// Search packages in registry
async fn search_packages(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> std::result::Result<Json<SearchPackagesResponse>, (StatusCode, Json<serde_json::Value>)> {
    // Create a fresh PackageManager for async search
    let pkgmgr = fresh_pkgmgr(&state).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Package manager init failed: {}", e) })),
        )
    })?;

    // Use async search to support skills.sh API
    let results = pkgmgr.search_async(&query.q).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(SearchPackagesResponse { results }))
}

#[derive(Serialize)]
struct SearchPackagesResponse {
    results: Vec<SkillEntry>,
}

/// Install package request
#[derive(Deserialize)]
struct InstallPackageRequest {
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    scan_after_install: bool,
    #[serde(default)]
    install_deps: bool,
}

/// A package manager for one operation, using the registries as they are
/// now (including ones added or removed in the UI since startup).
fn fresh_pkgmgr(state: &AppState) -> Result<PackageManager> {
    let mut config = state.config.clone();
    if let Some(pm) = state.pkgmgr.read().as_ref() {
        config.registry = pm.list_registries().into_iter().cloned().collect();
    }
    PackageManager::from_config(&config)
}

/// Make an installed package servable straight away.
fn register_installed(state: &AppState, pkgmgr: &PackageManager, name: &str, version: &str) {
    let dir = pkgmgr.skills_dir().join(name).join(version);
    if let Err(e) = state.registry.load_and_add(&dir) {
        warn!(skill = %name, "Installed, but could not load it: {}", e);
    }
}

/// Install a package
async fn install_package(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InstallPackageRequest>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    // Create a fresh PackageManager for async operation
    let pkgmgr = fresh_pkgmgr(&state).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Package manager init failed: {}", e) })),
        )
    })?;

    let result = if req.install_deps {
        let skill_ref = crate::pkgmgr::parse_skill_ref(&req.name);
        let results = pkgmgr
            .install_with_deps(&skill_ref, req.version.as_deref())
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e.to_string() })),
                )
            })?;
        // Return the main package result (last one installed)
        results.into_iter().last().ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "No packages installed" })),
            )
        })?
    } else {
        pkgmgr
            .install(&req.name, req.version.as_deref())
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e.to_string() })),
                )
            })?
    };

    register_installed(&state, &pkgmgr, &result.name, &result.version);

    // Optionally scan after install
    let scan_result = if req.scan_after_install && !result.already_installed {
        let skill_path = pkgmgr.skills_dir().join(&result.name).join(&result.version);
        match security_scan_skill(&skill_path) {
            Ok(scan) => {
                if let Some(ref store) = state.scan_store {
                    let _ = store.save_result(&scan);
                }
                Some(StoredScanResult::from_scan_result(scan))
            }
            Err(_) => None,
        }
    } else {
        None
    };

    Ok(Json(serde_json::json!({
        "success": true,
        "name": result.name,
        "version": result.version,
        "already_installed": result.already_installed,
        "scan_result": scan_result
    })))
}

/// Uninstall a package
async fn uninstall_package(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    pkgmgr.uninstall(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

/// List configured registries
async fn list_registries(
    State(state): State<Arc<AppState>>,
) -> std::result::Result<Json<RegistriesResponse>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    let registries: Vec<_> = pkgmgr
        .list_registries()
        .iter()
        .map(|r| {
            serde_json::json!({
                "name": r.name,
                "url": r.url,
                "priority": r.priority,
                "enabled": r.enabled,
                "registry_type": format!("{:?}", r.registry_type).to_lowercase()
            })
        })
        .collect();

    Ok(Json(RegistriesResponse { registries }))
}

#[derive(Serialize)]
struct RegistriesResponse {
    registries: Vec<serde_json::Value>,
}

/// Add a new registry
#[derive(Deserialize)]
struct AddRegistryRequest {
    name: String,
    url: String,
    #[serde(default = "default_registry_type")]
    registry_type: String,
    github_repo: Option<String>,
    #[serde(default = "default_branch")]
    branch: String,
    #[serde(default = "default_priority")]
    priority: u32,
}

fn default_registry_type() -> String {
    "standard".to_string()
}
fn default_branch() -> String {
    "main".to_string()
}
fn default_priority() -> u32 {
    50
}

async fn add_registry_endpoint(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AddRegistryRequest>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    use crate::config::{RegistryAuthType, RegistryConfig, RegistryType};

    let registry_type = match req.registry_type.as_str() {
        "github" => RegistryType::Github,
        "agentskillspro" | "asp" => RegistryType::AgentSkillsPro,
        _ => RegistryType::Standard,
    };

    let config = RegistryConfig {
        name: req.name.clone(),
        url: req.url,
        priority: req.priority,
        auth: if registry_type == RegistryType::Github {
            RegistryAuthType::Github
        } else {
            RegistryAuthType::None
        },
        auth_key_name: None,
        enabled: true,
        registry_type,
        github_repo: req.github_repo,
        branch: req.branch,
        last_sync: None,
    };

    let mut pkgmgr_guard = state.pkgmgr.write();
    let pkgmgr = pkgmgr_guard.as_mut().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    let entry = toml::Value::try_from(&config).ok();
    pkgmgr.add_registry(config).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;
    drop(pkgmgr_guard);

    // Persist, so the registry is still there after a restart
    let name = req.name.clone();
    let saved = entry
        .ok_or_else(|| Error::Config("cannot serialise registry".into()))
        .and_then(|entry| {
            crate::config::edit_config_file(state.config_path.as_deref(), |table| {
                let registries = crate::config::registry_array(table)?;
                registries
                    .retain(|r| r.get("name").and_then(|n| n.as_str()) != Some(name.as_str()));
                registries.push(entry);
                Ok(())
            })
        });

    Ok(Json(persisted_response(
        serde_json::json!({ "success": true, "name": req.name }),
        saved,
    )))
}

/// Add where a registry change was saved (or why it wasn't) to a response.
fn persisted_response(mut body: serde_json::Value, saved: Result<PathBuf>) -> serde_json::Value {
    match saved {
        Ok(path) => body["saved_to"] = serde_json::json!(path.display().to_string()),
        Err(e) => {
            warn!(
                "Registry change applies until restart; saving it failed: {}",
                e
            );
            body["warning"] = serde_json::json!(format!(
                "applies until the server restarts; could not save it to the config file: {}",
                e
            ));
        }
    }
    body
}

/// Remove a registry
async fn remove_registry_endpoint(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let mut pkgmgr_guard = state.pkgmgr.write();
    let pkgmgr = pkgmgr_guard.as_mut().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    pkgmgr.remove_registry(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;
    drop(pkgmgr_guard);

    let saved = crate::config::edit_config_file(state.config_path.as_deref(), |table| {
        crate::config::registry_array(table)?
            .retain(|r| r.get("name").and_then(|n| n.as_str()) != Some(name.as_str()));
        Ok(())
    });
    Ok(Json(persisted_response(
        serde_json::json!({ "success": true }),
        saved,
    )))
}

/// Sync a single registry
async fn update_single_registry(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr = fresh_pkgmgr(&state).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Package manager init failed: {}", e) })),
        )
    })?;

    let count = pkgmgr.update_registry(&name).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(
        serde_json::json!({ "success": true, "skills_count": count }),
    ))
}

/// Sync all registries
async fn update_all_registries(
    State(state): State<Arc<AppState>>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr = fresh_pkgmgr(&state).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Package manager init failed: {}", e) })),
        )
    })?;

    let result = pkgmgr.update().await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(serde_json::json!({
        "success": true,
        "skills_count": result.skills_count,
        "registries_updated": result.registries_updated
    })))
}

/// Pin a package version
async fn pin_package(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    pkgmgr.pin(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

/// Unpin a package version
async fn unpin_package(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    pkgmgr.unpin(&name).map_err(|e| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

/// Upgrade packages
#[derive(Deserialize)]
struct UpgradeRequest {
    name: Option<String>,
}

async fn upgrade_packages(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpgradeRequest>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr = fresh_pkgmgr(&state).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Package manager init failed: {}", e) })),
        )
    })?;

    let results = pkgmgr.upgrade(req.name.as_deref()).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let upgraded: Vec<_> = results
        .iter()
        .map(|r| {
            serde_json::json!({
                "name": r.name,
                "version": r.version,
                "already_installed": r.already_installed
            })
        })
        .collect();

    Ok(Json(
        serde_json::json!({ "success": true, "upgraded": upgraded }),
    ))
}

/// Get package dependencies
async fn get_package_dependencies(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pkgmgr_guard = state.pkgmgr.read();
    let pkgmgr = pkgmgr_guard.as_ref().ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Package manager not initialized" })),
        )
    })?;

    let dependencies = pkgmgr.resolve_dependencies(&name).unwrap_or_default();
    let missing = pkgmgr.check_dependencies(&name).unwrap_or_default();

    Ok(Json(serde_json::json!({
        "dependencies": dependencies,
        "missing": missing
    })))
}

// ============================================================================
// Security Scanning API
// ============================================================================

/// Run security scan request
#[derive(Deserialize)]
struct RunScanRequest {
    skill_name: String,
}

/// Run a security scan on a skill
async fn run_security_scan(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RunScanRequest>,
) -> std::result::Result<Json<StoredScanResult>, (StatusCode, Json<serde_json::Value>)> {
    // Get skill path from registry
    let skill = state.registry.get(&req.skill_name).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": format!("Skill '{}' not found", req.skill_name) })),
        )
    })?;

    let skill_dir = &skill.path;

    // Run scan
    let result = security_scan_skill(skill_dir).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    // Persist to SQLite
    if let Some(ref store) = state.scan_store {
        store.save_result(&result).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Failed to persist scan: {}", e) })),
            )
        })?;
    }

    Ok(Json(StoredScanResult::from_scan_result(result)))
}

/// Get latest scan results (one per skill)
async fn get_scan_results(State(state): State<Arc<AppState>>) -> Json<ScanResultsResponse> {
    let results = match &state.scan_store {
        Some(store) => store.get_latest_results().unwrap_or_default(),
        None => vec![],
    };
    Json(ScanResultsResponse { results })
}

#[derive(Serialize)]
struct ScanResultsResponse {
    results: Vec<StoredScanResult>,
}

/// Get scan history for a specific skill
async fn get_skill_scan_history(
    State(state): State<Arc<AppState>>,
    Path(skill_name): Path<String>,
) -> Json<SkillHistoryResponse> {
    let results = match &state.scan_store {
        Some(store) => store.get_skill_history(&skill_name).unwrap_or_default(),
        None => vec![],
    };
    Json(SkillHistoryResponse {
        skill_name,
        results,
    })
}

#[derive(Serialize)]
struct SkillHistoryResponse {
    skill_name: String,
    results: Vec<StoredScanResult>,
}

/// Get aggregate security summary
async fn get_security_summary(State(state): State<Arc<AppState>>) -> Json<ScanSummary> {
    let total_skills = state.registry.list().len();
    match &state.scan_store {
        Some(store) => Json(
            store
                .get_summary(total_skills)
                .unwrap_or_else(|_| ScanSummary::empty(total_skills)),
        ),
        None => Json(ScanSummary::empty(total_skills)),
    }
}

/// Scan all registered skills
async fn scan_all_skills(State(state): State<Arc<AppState>>) -> Json<ScanAllResponse> {
    let skills = state.registry.list();
    let mut results = Vec::new();
    let mut errors = Vec::new();

    for skill_meta in &skills {
        let skill_name = &skill_meta.name;
        match state.registry.get(skill_name) {
            Some(skill) => match security_scan_skill(&skill.path) {
                Ok(result) => {
                    if let Some(ref store) = state.scan_store {
                        let _ = store.save_result(&result);
                    }
                    results.push(StoredScanResult::from_scan_result(result));
                }
                Err(e) => {
                    errors.push(ScanErrorEntry {
                        skill_name: skill_name.clone(),
                        error: e.to_string(),
                    });
                }
            },
            None => {
                errors.push(ScanErrorEntry {
                    skill_name: skill_name.clone(),
                    error: "Skill not found in registry".to_string(),
                });
            }
        }
    }

    Json(ScanAllResponse {
        total: skills.len(),
        results,
        errors,
    })
}

#[derive(Serialize)]
struct ScanAllResponse {
    total: usize,
    results: Vec<StoredScanResult>,
    errors: Vec<ScanErrorEntry>,
}

#[derive(Serialize)]
struct ScanErrorEntry {
    skill_name: String,
    error: String,
}

// ============================================================================
// Audit Log API
// ============================================================================

/// Audit query parameters
#[derive(Deserialize)]
struct AuditQuery {
    #[serde(default = "default_audit_limit")]
    limit: usize,
}

fn default_audit_limit() -> usize {
    100
}

/// Get recent audit entries
async fn get_recent_audit(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AuditQuery>,
) -> Json<AuditResponse> {
    let mut entries = state
        .audit
        .as_ref()
        .map(|a| a.recent(query.limit.min(1000)))
        .unwrap_or_default();
    entries.reverse(); // newest first
    Json(AuditResponse { entries })
}

#[derive(Serialize)]
struct AuditResponse {
    entries: Vec<ServerAuditEntry>,
}

// ============================================================================
// Dashboard API
// ============================================================================

/// Get dashboard statistics
async fn get_dashboard_stats(State(state): State<Arc<AppState>>) -> Json<DashboardStats> {
    // Count skills in registry
    let skills = state.registry.list();
    let skill_count = skills.len();

    // Count agents
    let agents = state.agents.read();
    let agent_list = agents.list_agents();
    let agent_count = agent_list.len();
    let total_agent_skills: usize = agent_list.iter().map(|a| a.skill_count).sum();

    // Count installed packages
    let installed_count = {
        let pkgmgr_guard = state.pkgmgr.read();
        pkgmgr_guard
            .as_ref()
            .and_then(|p| p.list_installed().ok())
            .map(|l| l.len())
            .unwrap_or(0)
    };

    // Security summary from scan store
    let (scans_count, issues_count, critical_count) = match &state.scan_store {
        Some(store) => {
            let results = store.get_latest_results().unwrap_or_default();
            let scans = results.len();
            let issues: usize = results.iter().map(|r| r.issues.len()).sum();
            let critical = results
                .iter()
                .filter(|r| r.overall_status == "CRITICAL")
                .count();
            (scans, issues, critical)
        }
        None => (0, 0, 0),
    };

    Json(DashboardStats {
        skills: SkillStats {
            total: skill_count,
            // Note: runtime_type is in LoadedSkill, not SkillMetadata, so we just report counts
            with_scripts: 0, // Would require loading all skills to check
            with_wasm: 0,    // Would require loading all skills to check
        },
        agents: AgentStats {
            total: agent_count,
            total_skills: total_agent_skills,
            directories: agent_list.iter().map(|a| a.name.clone()).collect(),
        },
        packages: PackageStats {
            installed: installed_count,
        },
        security: SecurityStats {
            scans: scans_count,
            issues: issues_count,
            critical: critical_count,
        },
    })
}

#[derive(Serialize)]
struct DashboardStats {
    skills: SkillStats,
    agents: AgentStats,
    packages: PackageStats,
    security: SecurityStats,
}

#[derive(Serialize)]
struct SkillStats {
    total: usize,
    with_scripts: usize,
    with_wasm: usize,
}

#[derive(Serialize)]
struct AgentStats {
    total: usize,
    total_skills: usize,
    directories: Vec<String>,
}

#[derive(Serialize)]
struct PackageStats {
    installed: usize,
}

#[derive(Serialize)]
struct SecurityStats {
    scans: usize,
    issues: usize,
    critical: usize,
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
