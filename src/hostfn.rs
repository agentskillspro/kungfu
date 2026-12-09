//! Host functions for WASM skills
//!
//! Provides runtime capabilities to skills:
//! - HTTP requests
//! - Logging
//! - Environment variables
//! - Time

use parking_lot::Mutex;
use std::collections::HashMap;
use wasmtime::*;

/// HTTP response stored after a request
#[derive(Default)]
pub struct StoredHttpResponse {
    pub status: u16,
    pub body: String,
    pub error: Option<String>,
}

/// Largest HTTP response body handed back to a skill.
const MAX_HTTP_BODY: usize = 1024 * 1024;
/// Per-request timeout for skill HTTP calls.
const HTTP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// Most log entries kept per execution.
const MAX_LOG_ENTRIES: usize = 1000;
/// Longest single log message copied out of guest memory.
const MAX_LOG_MESSAGE: usize = 8 * 1024;
/// Total log bytes kept per execution.
const MAX_LOG_BYTES: usize = 256 * 1024;
/// Longest URL, header value or env key accepted from a guest.
const MAX_SMALL_STRING: usize = 8 * 1024;
/// Largest request body a guest may send.
const MAX_REQUEST_BODY: usize = 1024 * 1024;

/// What network access a skill execution has.
#[derive(Debug, Clone, Default)]
pub struct NetworkPolicy {
    /// The skill declared network access and the operator allows it
    pub allowed: bool,
    /// If non-empty, only these hosts (or their subdomains) may be contacted
    pub allowed_hosts: Vec<String>,
    /// Allow private, loopback, link-local and similar addresses
    pub allow_private: bool,
}

/// Host function state shared across calls
pub struct HostState {
    /// Logs collected during execution
    pub logs: Mutex<Vec<LogEntry>>,
    /// Environment variables allowed for this skill
    pub env_vars: HashMap<String, String>,
    /// Network access for this execution
    pub network: NetworkPolicy,
    /// Runtime used to drive HTTP requests from the (blocking) guest thread
    pub handle: tokio::runtime::Handle,
    /// Last HTTP response (for response body retrieval)
    pub last_http_response: Mutex<StoredHttpResponse>,
    /// Bytes of log output kept so far
    log_bytes: Mutex<usize>,
    /// When the execution's wall-clock budget runs out. Host calls that
    /// block (HTTP) must finish by then; epoch interruption can't stop them.
    pub deadline: std::time::Instant,
}

impl HostState {
    pub fn new(
        env_vars: HashMap<String, String>,
        network: NetworkPolicy,
        handle: tokio::runtime::Handle,
        deadline: std::time::Instant,
    ) -> Self {
        Self {
            logs: Mutex::new(Vec::new()),
            env_vars,
            network,
            handle,
            last_http_response: Mutex::new(StoredHttpResponse::default()),
            log_bytes: Mutex::new(0),
            deadline,
        }
    }

    /// Keep a log line if the execution's log budget allows. Returns whether
    /// it was kept (only kept lines are also sent to the server's log).
    fn push_log(&self, level: LogLevel, message: String) -> bool {
        let mut logs = self.logs.lock();
        let mut bytes = self.log_bytes.lock();
        if logs.len() >= MAX_LOG_ENTRIES || *bytes >= MAX_LOG_BYTES {
            return false;
        }
        *bytes += message.len();
        let message = if *bytes >= MAX_LOG_BYTES || logs.len() + 1 == MAX_LOG_ENTRIES {
            format!("{}\n[log limit reached; further output dropped]", message)
        } else {
            message
        };
        logs.push(LogEntry {
            level,
            message,
            timestamp: chrono::Utc::now(),
        });
        true
    }

    pub fn take_logs(&self) -> Vec<LogEntry> {
        std::mem::take(&mut *self.logs.lock())
    }
}

/// Log entry from skill
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
    #[allow(dead_code)]
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogLevel::Debug => write!(f, "DEBUG"),
            LogLevel::Info => write!(f, "INFO"),
            LogLevel::Warn => write!(f, "WARN"),
            LogLevel::Error => write!(f, "ERROR"),
        }
    }
}

/// Add host functions to the linker
pub fn add_host_functions<T>(linker: &mut Linker<T>) -> Result<(), wasmtime::Error>
where
    T: AsRef<HostState> + 'static,
{
    // ===== Logging Functions =====

    // log_info(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_info",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_log_message(&mut caller, ptr, len) {
                if caller.data().as_ref().push_log(LogLevel::Info, msg.clone()) {
                    tracing::info!(target: "skill", "{}", msg);
                }
            }
        },
    )?;

    // log_warn(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_warn",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_log_message(&mut caller, ptr, len) {
                if caller.data().as_ref().push_log(LogLevel::Warn, msg.clone()) {
                    tracing::warn!(target: "skill", "{}", msg);
                }
            }
        },
    )?;

    // log_error(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_error",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_log_message(&mut caller, ptr, len) {
                if caller
                    .data()
                    .as_ref()
                    .push_log(LogLevel::Error, msg.clone())
                {
                    tracing::error!(target: "skill", "{}", msg);
                }
            }
        },
    )?;

    // log_debug(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_debug",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_log_message(&mut caller, ptr, len) {
                if caller
                    .data()
                    .as_ref()
                    .push_log(LogLevel::Debug, msg.clone())
                {
                    tracing::debug!(target: "skill", "{}", msg);
                }
            }
        },
    )?;

    // ===== Time Functions =====

    // time_now() -> i64 (milliseconds since epoch)
    linker.func_wrap("kungfu", "time_now", || -> i64 {
        chrono::Utc::now().timestamp_millis()
    })?;

    // ===== Environment Functions =====

    // env_get(key_ptr: i32, key_len: i32, out_ptr: i32, out_cap: i32) -> i32
    // Returns: length of value written, or -1 if not found, -2 if buffer too small
    linker.func_wrap(
        "kungfu",
        "env_get",
        |mut caller: Caller<'_, T>,
         key_ptr: i32,
         key_len: i32,
         out_ptr: i32,
         out_cap: i32|
         -> i32 {
            let key = match read_string(&mut caller, key_ptr, key_len, MAX_SMALL_STRING) {
                Some(k) => k,
                None => return -1,
            };

            let value = {
                let state = caller.data().as_ref();
                state.env_vars.get(&key).cloned()
            };

            match value {
                Some(v) => {
                    let bytes = v.as_bytes();
                    if bytes.len() > out_cap as usize {
                        return -2; // Buffer too small
                    }

                    if let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory())
                    {
                        if memory.write(&mut caller, out_ptr as usize, bytes).is_ok() {
                            return bytes.len() as i32;
                        }
                    }
                    -1
                }
                None => -1,
            }
        },
    )?;

    // ===== HTTP Functions =====

    // http_get(url_ptr: i32, url_len: i32) -> i32 (status code, or negative for error)
    linker.func_wrap(
        "kungfu",
        "http_get",
        |mut caller: Caller<'_, T>, url_ptr: i32, url_len: i32| -> i32 {
            let url = match read_string(&mut caller, url_ptr, url_len, MAX_SMALL_STRING) {
                Some(u) => u,
                None => return -1,
            };

            let result = http_request(caller.data().as_ref(), reqwest::Method::GET, &url, None);
            let status = result.status as i32;
            *caller.data().as_ref().last_http_response.lock() = result;
            status
        },
    )?;

    // http_post(url_ptr, url_len, body_ptr, body_len, content_type_ptr, content_type_len) -> i32
    linker.func_wrap(
        "kungfu",
        "http_post",
        |mut caller: Caller<'_, T>,
         url_ptr: i32,
         url_len: i32,
         body_ptr: i32,
         body_len: i32,
         ct_ptr: i32,
         ct_len: i32|
         -> i32 {
            let url = match read_string(&mut caller, url_ptr, url_len, MAX_SMALL_STRING) {
                Some(u) => u,
                None => return -1,
            };
            let body = match read_string(&mut caller, body_ptr, body_len, MAX_REQUEST_BODY) {
                Some(b) => b,
                None => return -2,
            };
            let content_type = match read_string(&mut caller, ct_ptr, ct_len, MAX_SMALL_STRING) {
                Some(ct) => ct,
                None => "application/json".to_string(),
            };

            let result = http_request(
                caller.data().as_ref(),
                reqwest::Method::POST,
                &url,
                Some((body, content_type)),
            );
            let status = result.status as i32;
            *caller.data().as_ref().last_http_response.lock() = result;
            status
        },
    )?;

    // http_response_len() -> i32 (length of last response body)
    linker.func_wrap(
        "kungfu",
        "http_response_len",
        |caller: Caller<'_, T>| -> i32 {
            caller.data().as_ref().last_http_response.lock().body.len() as i32
        },
    )?;

    // http_response_body(out_ptr: i32, out_cap: i32) -> i32 (bytes written, or -1 if error)
    linker.func_wrap(
        "kungfu",
        "http_response_body",
        |mut caller: Caller<'_, T>, out_ptr: i32, out_cap: i32| -> i32 {
            let body = {
                caller
                    .data()
                    .as_ref()
                    .last_http_response
                    .lock()
                    .body
                    .clone()
            };

            let bytes = body.as_bytes();
            if bytes.len() > out_cap as usize {
                return -1; // Buffer too small
            }

            if let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) {
                if memory.write(&mut caller, out_ptr as usize, bytes).is_ok() {
                    return bytes.len() as i32;
                }
            }
            -2 // Write failed
        },
    )?;

    // http_response_error(out_ptr: i32, out_cap: i32) -> i32 (error message length, 0 if no error)
    linker.func_wrap(
        "kungfu",
        "http_response_error",
        |mut caller: Caller<'_, T>, out_ptr: i32, out_cap: i32| -> i32 {
            let error = {
                caller
                    .data()
                    .as_ref()
                    .last_http_response
                    .lock()
                    .error
                    .clone()
            };

            match error {
                Some(msg) => {
                    let bytes = msg.as_bytes();
                    if bytes.len() > out_cap as usize {
                        return bytes.len() as i32; // Return required size
                    }
                    if let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory())
                    {
                        if memory.write(&mut caller, out_ptr as usize, bytes).is_ok() {
                            return bytes.len() as i32;
                        }
                    }
                    -1
                }
                None => 0, // No error
            }
        },
    )?;

    Ok(())
}

/// Read a string from WASM memory
fn read_string<T>(caller: &mut Caller<'_, T>, ptr: i32, len: i32, max: usize) -> Option<String> {
    let len = usize::try_from(len).ok().filter(|l| *l <= max)?;
    let memory = caller.get_export("memory")?.into_memory()?;
    let data = memory.data(caller);

    let start = usize::try_from(ptr).ok()?;
    let end = start.checked_add(len)?;
    String::from_utf8(data.get(start..end)?.to_vec()).ok()
}

/// Copy at most MAX_LOG_MESSAGE bytes of a guest log message.
fn read_log_message<T>(caller: &mut Caller<'_, T>, ptr: i32, len: i32) -> Option<String> {
    let len = usize::try_from(len).ok()?;
    let take = len.min(MAX_LOG_MESSAGE);
    let memory = caller.get_export("memory")?.into_memory()?;
    let data = memory.data(caller);
    let start = usize::try_from(ptr).ok()?;
    let bytes = data.get(start..start.checked_add(take)?)?;
    let mut text = String::from_utf8_lossy(bytes).into_owned();
    if take < len {
        text.push_str(&format!(" [truncated {} bytes]", len - take));
    }
    Some(text)
}

fn http_error(message: impl Into<String>) -> StoredHttpResponse {
    StoredHttpResponse {
        status: 0,
        body: String::new(),
        error: Some(message.into()),
    }
}

/// Addresses a skill may not reach unless the operator allows private
/// networking: loopback, private, link-local (incl. cloud metadata),
/// CGNAT, unspecified, multicast, documentation and IPv6 equivalents.
pub fn is_restricted_ip(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])) // CGNAT
                || (o[0] == 192 && o[1] == 0 && o[2] == 0) // IETF protocol assignments
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // benchmarking
                || o[0] >= 240
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_restricted_ip(IpAddr::V4(v4));
            }
            let seg = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00 // unique local
                || (seg[0] & 0xffc0) == 0xfe80 // link local
                || (seg[0] == 0x2001 && seg[1] == 0x0db8) // documentation
                || (seg[0] == 0x64 && seg[1] == 0xff9b) // NAT64
        }
    }
}

fn host_allowed(host: &str, allowed_hosts: &[String]) -> bool {
    allowed_hosts.is_empty()
        || allowed_hosts.iter().any(|allowed| {
            let allowed = allowed.trim_start_matches("*.").to_ascii_lowercase();
            host == allowed || host.ends_with(&format!(".{}", allowed))
        })
}

/// Perform an HTTP request for a skill under its network policy. The host is
/// resolved once, every address is checked, and the connection is pinned to
/// a checked address so DNS rebinding can't swap it afterwards. Redirects are
/// not followed.
fn http_request(
    state: &HostState,
    method: reqwest::Method,
    url: &str,
    body: Option<(String, String)>,
) -> StoredHttpResponse {
    let policy = &state.network;
    if !policy.allowed {
        return http_error(
            "network access denied: declare `capabilities.http: true` in SKILL.md \
             (and the server must not set [runtime] network_access = \"none\")",
        );
    }
    let parsed = match reqwest::Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => u,
        Ok(_) => return http_error("only http and https URLs are allowed"),
        Err(e) => return http_error(format!("invalid URL: {}", e)),
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return http_error("URL has no host");
    };
    if !host_allowed(&host, &policy.allowed_hosts) {
        return http_error(format!("host {} is not in the skill's allowed_hosts", host));
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let allow_private = policy.allow_private;

    // DNS, connect and the body read all count against the execution's
    // remaining time (and at most HTTP_TIMEOUT).
    let remaining = state
        .deadline
        .saturating_duration_since(std::time::Instant::now())
        .min(HTTP_TIMEOUT);
    if remaining.is_zero() {
        return http_error("execution time limit reached");
    }

    let request = async move {
        let lookup_host = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        let addrs: Vec<std::net::SocketAddr> =
            match tokio::net::lookup_host((lookup_host.as_str(), port)).await {
                Ok(addrs) => addrs.collect(),
                Err(e) => return http_error(format!("cannot resolve {}: {}", host, e)),
            };
        if addrs.is_empty() {
            return http_error(format!("cannot resolve {}", host));
        }
        if !allow_private && addrs.iter().any(|a| is_restricted_ip(a.ip())) {
            return http_error(format!(
                "{} resolves to a private or reserved address; blocked \
                 (set [runtime] allow_private_network = true to permit)",
                host
            ));
        }

        let client = match reqwest::Client::builder()
            .timeout(remaining)
            .redirect(reqwest::redirect::Policy::none())
            .resolve(&lookup_host, addrs[0])
            .user_agent("kungfu-skill/1")
            .build()
        {
            Ok(c) => c,
            Err(e) => return http_error(format!("HTTP client error: {}", e)),
        };
        let mut request = client.request(method, parsed);
        if let Some((body, content_type)) = body {
            request = request.header("Content-Type", content_type).body(body);
        }
        let mut response = match request.send().await {
            Ok(r) => r,
            Err(e) => return http_error(format!("Request failed: {}", e)),
        };
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if bytes.len() + chunk.len() > MAX_HTTP_BODY {
                        return StoredHttpResponse {
                            status,
                            body: String::new(),
                            error: Some(format!("response body exceeds {} bytes", MAX_HTTP_BODY)),
                        };
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(e) => {
                    return StoredHttpResponse {
                        status,
                        body: String::new(),
                        error: Some(format!("Failed to read body: {}", e)),
                    }
                }
            }
        }
        StoredHttpResponse {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            error: None,
        }
    };
    state.handle.block_on(async move {
        tokio::time::timeout(remaining, request)
            .await
            .unwrap_or_else(|_| http_error("request exceeded the execution time limit"))
    })
}

/// Write a string to WASM memory at the given pointer
#[allow(dead_code)]
fn write_string<T>(caller: &mut Caller<'_, T>, ptr: i32, s: &str) -> bool {
    if let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) {
        return memory.write(caller, ptr as usize, s.as_bytes()).is_ok();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(policy: NetworkPolicy, handle: tokio::runtime::Handle) -> HostState {
        HostState::new(
            HashMap::new(),
            policy,
            handle,
            std::time::Instant::now() + std::time::Duration::from_secs(30),
        )
    }

    fn run(policy: NetworkPolicy, url: &str) -> StoredHttpResponse {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let handle = rt.handle().clone();
        let url = url.to_string();
        // http_request blocks on the handle, like the guest thread does.
        std::thread::spawn(move || {
            http_request(&state(policy, handle), reqwest::Method::GET, &url, None)
        })
        .join()
        .unwrap()
    }

    #[test]
    fn test_log_level_display() {
        assert_eq!(format!("{}", LogLevel::Info), "INFO");
        assert_eq!(format!("{}", LogLevel::Error), "ERROR");
    }

    #[test]
    fn network_requires_capability() {
        let r = run(NetworkPolicy::default(), "https://example.com/");
        assert!(r.error.unwrap().contains("network access denied"));
    }

    #[test]
    fn private_addresses_are_blocked() {
        let policy = NetworkPolicy {
            allowed: true,
            ..Default::default()
        };
        for url in [
            "http://127.0.0.1:9/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]:9/",
            "http://10.0.0.1/",
            "http://localhost:9/",
        ] {
            let r = run(policy.clone(), url);
            assert!(
                r.error
                    .as_deref()
                    .unwrap_or("")
                    .contains("private or reserved"),
                "{url}: {:?}",
                r.error
            );
        }
    }

    #[test]
    fn allowed_hosts_are_enforced() {
        let policy = NetworkPolicy {
            allowed: true,
            allowed_hosts: vec!["api.example.com".into()],
            allow_private: false,
        };
        let r = run(policy, "https://evil.example.net/");
        assert!(r.error.unwrap().contains("allowed_hosts"));
        assert!(host_allowed(
            "v2.api.example.com",
            &["api.example.com".into()]
        ));
        assert!(!host_allowed(
            "notapi.example.com",
            &["api.example.com".into()]
        ));
    }

    #[test]
    fn non_http_schemes_are_rejected() {
        let policy = NetworkPolicy {
            allowed: true,
            ..Default::default()
        };
        let r = run(policy, "file:///etc/passwd");
        assert!(r.error.unwrap().contains("only http"));
    }

    #[test]
    fn restricted_ip_ranges() {
        for ip in [
            "100.64.0.1",
            "0.0.0.0",
            "::ffff:127.0.0.1",
            "fd00::1",
            "fe80::1",
            "192.168.1.1",
        ] {
            assert!(is_restricted_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["93.184.216.34", "2606:2800:220:1::1"] {
            assert!(!is_restricted_ip(ip.parse().unwrap()), "{ip}");
        }
    }
}
