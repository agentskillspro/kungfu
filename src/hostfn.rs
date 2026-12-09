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

/// Host function state shared across calls
pub struct HostState {
    /// Logs collected during execution
    pub logs: Mutex<Vec<LogEntry>>,
    /// Environment variables allowed for this skill
    pub env_vars: HashMap<String, String>,
    /// HTTP client for making requests
    pub http_client: reqwest::Client,
    /// Memory reference for reading/writing strings
    #[allow(dead_code)]
    pub memory: Option<Memory>,
    /// Last HTTP response (for response body retrieval)
    pub last_http_response: Mutex<StoredHttpResponse>,
}

impl HostState {
    pub fn new(env_vars: HashMap<String, String>) -> Self {
        Self {
            logs: Mutex::new(Vec::new()),
            env_vars,
            http_client: reqwest::Client::new(),
            memory: None,
            last_http_response: Mutex::new(StoredHttpResponse::default()),
        }
    }

    #[allow(dead_code)]
    pub fn set_memory(&mut self, memory: Memory) {
        self.memory = Some(memory);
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
            if let Some(msg) = read_string(&mut caller, ptr, len) {
                let state = caller.data().as_ref();
                state.logs.lock().push(LogEntry {
                    level: LogLevel::Info,
                    message: msg.clone(),
                    timestamp: chrono::Utc::now(),
                });
                tracing::info!(target: "skill", "{}", msg);
            }
        },
    )?;

    // log_warn(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_warn",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_string(&mut caller, ptr, len) {
                let state = caller.data().as_ref();
                state.logs.lock().push(LogEntry {
                    level: LogLevel::Warn,
                    message: msg.clone(),
                    timestamp: chrono::Utc::now(),
                });
                tracing::warn!(target: "skill", "{}", msg);
            }
        },
    )?;

    // log_error(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_error",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_string(&mut caller, ptr, len) {
                let state = caller.data().as_ref();
                state.logs.lock().push(LogEntry {
                    level: LogLevel::Error,
                    message: msg.clone(),
                    timestamp: chrono::Utc::now(),
                });
                tracing::error!(target: "skill", "{}", msg);
            }
        },
    )?;

    // log_debug(ptr: i32, len: i32)
    linker.func_wrap(
        "kungfu",
        "log_debug",
        |mut caller: Caller<'_, T>, ptr: i32, len: i32| {
            if let Some(msg) = read_string(&mut caller, ptr, len) {
                let state = caller.data().as_ref();
                state.logs.lock().push(LogEntry {
                    level: LogLevel::Debug,
                    message: msg.clone(),
                    timestamp: chrono::Utc::now(),
                });
                tracing::debug!(target: "skill", "{}", msg);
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
            let key = match read_string(&mut caller, key_ptr, key_len) {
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
            let url = match read_string(&mut caller, url_ptr, url_len) {
                Some(u) => u,
                None => return -1,
            };

            // Get the HTTP client from state
            let client = caller.data().as_ref().http_client.clone();

            // Execute HTTP request using blocking runtime
            let result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    match client.get(&url).send().await {
                        Ok(response) => {
                            let status = response.status().as_u16();
                            match response.text().await {
                                Ok(body) => StoredHttpResponse {
                                    status,
                                    body,
                                    error: None,
                                },
                                Err(e) => StoredHttpResponse {
                                    status,
                                    body: String::new(),
                                    error: Some(format!("Failed to read body: {}", e)),
                                },
                            }
                        }
                        Err(e) => StoredHttpResponse {
                            status: 0,
                            body: String::new(),
                            error: Some(format!("Request failed: {}", e)),
                        },
                    }
                })
            });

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
            let url = match read_string(&mut caller, url_ptr, url_len) {
                Some(u) => u,
                None => return -1,
            };
            let body = match read_string(&mut caller, body_ptr, body_len) {
                Some(b) => b,
                None => return -2,
            };
            let content_type = match read_string(&mut caller, ct_ptr, ct_len) {
                Some(ct) => ct,
                None => "application/json".to_string(),
            };

            let client = caller.data().as_ref().http_client.clone();

            let result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    match client
                        .post(&url)
                        .header("Content-Type", content_type)
                        .body(body)
                        .send()
                        .await
                    {
                        Ok(response) => {
                            let status = response.status().as_u16();
                            match response.text().await {
                                Ok(body) => StoredHttpResponse {
                                    status,
                                    body,
                                    error: None,
                                },
                                Err(e) => StoredHttpResponse {
                                    status,
                                    body: String::new(),
                                    error: Some(format!("Failed to read body: {}", e)),
                                },
                            }
                        }
                        Err(e) => StoredHttpResponse {
                            status: 0,
                            body: String::new(),
                            error: Some(format!("Request failed: {}", e)),
                        },
                    }
                })
            });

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
fn read_string<T>(caller: &mut Caller<'_, T>, ptr: i32, len: i32) -> Option<String> {
    let memory = caller.get_export("memory")?.into_memory()?;
    let data = memory.data(caller);

    let start = ptr as usize;
    let end = start + len as usize;

    if end > data.len() {
        return None;
    }

    String::from_utf8(data[start..end].to_vec()).ok()
}

/// Write a string to WASM memory at the given pointer
#[allow(dead_code)]
fn write_string<T>(caller: &mut Caller<'_, T>, ptr: i32, s: &str) -> bool {
    if let Some(memory) = caller.get_export("memory").and_then(|e| e.into_memory()) {
        return memory.write(caller, ptr as usize, s.as_bytes()).is_ok();
    }
    false
}

// ===== Async Host Functions (HTTP) =====
// These need special handling because they're async

/// HTTP GET request result
#[allow(dead_code)]
#[derive(Debug)]
pub struct HttpResult {
    pub status: u16,
    pub body: String,
    pub error: Option<String>,
}

/// Perform an HTTP GET request (called from async context)
#[allow(dead_code)]
pub async fn http_get(url: &str, client: &reqwest::Client) -> HttpResult {
    match client.get(url).send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            match response.text().await {
                Ok(body) => HttpResult {
                    status,
                    body,
                    error: None,
                },
                Err(e) => HttpResult {
                    status,
                    body: String::new(),
                    error: Some(format!("Failed to read body: {}", e)),
                },
            }
        }
        Err(e) => HttpResult {
            status: 0,
            body: String::new(),
            error: Some(format!("Request failed: {}", e)),
        },
    }
}

/// Perform an HTTP POST request (called from async context)
#[allow(dead_code)]
pub async fn http_post(
    url: &str,
    body: &str,
    content_type: &str,
    client: &reqwest::Client,
) -> HttpResult {
    match client
        .post(url)
        .header("Content-Type", content_type)
        .body(body.to_string())
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status().as_u16();
            match response.text().await {
                Ok(body) => HttpResult {
                    status,
                    body,
                    error: None,
                },
                Err(e) => HttpResult {
                    status,
                    body: String::new(),
                    error: Some(format!("Failed to read body: {}", e)),
                },
            }
        }
        Err(e) => HttpResult {
            status: 0,
            body: String::new(),
            error: Some(format!("Request failed: {}", e)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_level_display() {
        assert_eq!(format!("{}", LogLevel::Info), "INFO");
        assert_eq!(format!("{}", LogLevel::Error), "ERROR");
    }
}
