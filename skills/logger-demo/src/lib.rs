//! Logger Demo WASM Skill
//!
//! Demonstrates using OpenSkills host functions for logging and time.

use serde::{Deserialize, Serialize};
use std::alloc::{alloc as allocate, Layout};
use std::slice;

// ===== Host Function Imports =====
// These functions are provided by the OpenSkills runtime

#[link(wasm_import_module = "openskills")]
extern "C" {
    /// Log an info message
    fn log_info(ptr: i32, len: i32);
    /// Log a warning message
    fn log_warn(ptr: i32, len: i32);
    /// Log an error message
    fn log_error(ptr: i32, len: i32);
    /// Log a debug message
    fn log_debug(ptr: i32, len: i32);
    /// Get current timestamp in milliseconds
    fn time_now() -> i64;
    /// Get environment variable
    fn env_get(key_ptr: i32, key_len: i32, out_ptr: i32, out_cap: i32) -> i32;
}

// ===== Helper Functions =====

fn log(level: &str, msg: &str) {
    let bytes = msg.as_bytes();
    let ptr = bytes.as_ptr() as i32;
    let len = bytes.len() as i32;

    unsafe {
        match level {
            "info" => log_info(ptr, len),
            "warn" => log_warn(ptr, len),
            "error" => log_error(ptr, len),
            "debug" => log_debug(ptr, len),
            _ => log_info(ptr, len),
        }
    }
}

fn get_timestamp() -> i64 {
    unsafe { time_now() }
}

fn get_env(key: &str) -> Option<String> {
    let key_bytes = key.as_bytes();
    let key_ptr = key_bytes.as_ptr() as i32;
    let key_len = key_bytes.len() as i32;

    // Allocate buffer for result
    let mut buffer = vec![0u8; 1024];
    let out_ptr = buffer.as_mut_ptr() as i32;
    let out_cap = buffer.len() as i32;

    let result = unsafe { env_get(key_ptr, key_len, out_ptr, out_cap) };

    if result > 0 {
        buffer.truncate(result as usize);
        String::from_utf8(buffer).ok()
    } else {
        None
    }
}

// ===== Skill Interface =====

#[derive(Deserialize)]
struct Input {
    message: String,
    #[serde(default)]
    log_level: Option<String>,
}

#[derive(Serialize)]
struct Output {
    message: String,
    timestamp_ms: i64,
    env_user: Option<String>,
}

#[no_mangle]
pub extern "C" fn alloc(size: i32) -> i32 {
    let layout = Layout::from_size_align(size as usize, 1).unwrap();
    unsafe { allocate(layout) as i32 }
}

#[no_mangle]
pub extern "C" fn execute(input_ptr: i32, input_len: i32) -> i32 {
    // Read input from memory
    let input_bytes = unsafe {
        slice::from_raw_parts(input_ptr as *const u8, input_len as usize)
    };

    // Parse input JSON
    let input: Input = match serde_json::from_slice(input_bytes) {
        Ok(v) => v,
        Err(e) => {
            log("error", &format!("Failed to parse input: {}", e));
            return write_error(&format!("Failed to parse input: {}", e));
        }
    };

    // Get timestamp
    let timestamp = get_timestamp();

    // Log based on requested level
    let level = input.log_level.as_deref().unwrap_or("info");
    log(level, &format!("Processing message: {}", input.message));
    log("debug", &format!("Timestamp: {}", timestamp));

    // Try to get USER env var (if allowed in manifest)
    let user = get_env("USER");
    if let Some(ref u) = user {
        log("info", &format!("Running as user: {}", u));
    }

    // Create output
    let output = Output {
        message: format!("Logged: {}", input.message),
        timestamp_ms: timestamp,
        env_user: user,
    };

    log("info", "Execution complete");

    // Serialize output
    let output_json = match serde_json::to_string(&output) {
        Ok(v) => v,
        Err(e) => {
            log("error", &format!("Failed to serialize output: {}", e));
            return write_error(&format!("Failed to serialize output: {}", e));
        }
    };

    write_output(&output_json)
}

fn write_output(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let layout = Layout::from_size_align(4 + bytes.len(), 1).unwrap();
    unsafe {
        let ptr = allocate(layout);
        std::ptr::copy_nonoverlapping((bytes.len() as u32).to_le_bytes().as_ptr(), ptr, 4);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.add(4), bytes.len());
        ptr as i32
    }
}

fn write_error(msg: &str) -> i32 {
    #[derive(Serialize)]
    struct ErrorOutput {
        error: String,
    }
    let output = ErrorOutput { error: msg.to_string() };
    let json = serde_json::to_string(&output).unwrap_or_else(|_| r#"{"error":"unknown"}"#.to_string());
    write_output(&json)
}
