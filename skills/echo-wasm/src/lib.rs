//! Echo WASM Skill
//!
//! A simple skill that echoes the input message back with metadata.

use serde::{Deserialize, Serialize};
use std::alloc::{alloc as allocate, Layout};
use std::slice;

/// Input schema
#[derive(Deserialize)]
struct Input {
    message: String,
}

/// Output schema
#[derive(Serialize)]
struct Output {
    echoed: String,
    length: usize,
}

/// Allocate memory for the host to write input
#[no_mangle]
pub extern "C" fn alloc(size: i32) -> i32 {
    let layout = Layout::from_size_align(size as usize, 1).unwrap();
    unsafe {
        let ptr = allocate(layout);
        ptr as i32
    }
}

/// Main execute function called by the runtime
///
/// # Arguments
/// * `input_ptr` - Pointer to JSON input string
/// * `input_len` - Length of input string
///
/// # Returns
/// Pointer to output (length-prefixed: first 4 bytes are length, then JSON string)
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
            return write_error(&format!("Failed to parse input: {}", e));
        }
    };

    // Process: create output
    let output = Output {
        length: input.message.len(),
        echoed: input.message,
    };

    // Serialize output
    let output_json = match serde_json::to_string(&output) {
        Ok(v) => v,
        Err(e) => {
            return write_error(&format!("Failed to serialize output: {}", e));
        }
    };

    // Write output to memory (length-prefixed)
    write_output(&output_json)
}

/// Write output string to memory with length prefix
fn write_output(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let total_len = 4 + bytes.len();

    let layout = Layout::from_size_align(total_len, 1).unwrap();
    unsafe {
        let ptr = allocate(layout);

        // Write length as little-endian u32
        let len_bytes = (bytes.len() as u32).to_le_bytes();
        std::ptr::copy_nonoverlapping(len_bytes.as_ptr(), ptr, 4);

        // Write string bytes
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.add(4), bytes.len());

        ptr as i32
    }
}

/// Write error response
fn write_error(msg: &str) -> i32 {
    #[derive(Serialize)]
    struct ErrorOutput {
        error: String,
    }

    let output = ErrorOutput {
        error: msg.to_string(),
    };

    let json = serde_json::to_string(&output).unwrap_or_else(|_| r#"{"error":"unknown"}"#.to_string());
    write_output(&json)
}
