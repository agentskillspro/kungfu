# Host Functions Reference

Reference for host functions available to WASM skills.

## Overview

WASM skills can import functions from the `openskills` module. These functions provide controlled access to system capabilities.

```wat
(import "openskills" "log_info" (func $log_info (param i32 i32)))
```

## Function Categories

| Category | Capability Required | Functions |
|----------|---------------------|-----------|
| Logging | None | log_info, log_warn, log_error, log_debug |
| Time | None | time_now |
| Environment | env_vars | env_get |
| HTTP | http: true | http_get, http_post, http_response_* |

## Logging Functions

Always available, no capability required.

### log_info

Log an informational message.

```c
void log_info(i32 ptr, i32 len);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| ptr | i32 | Pointer to message string |
| len | i32 | Length of message |

### log_warn

Log a warning message.

```c
void log_warn(i32 ptr, i32 len);
```

### log_error

Log an error message.

```c
void log_error(i32 ptr, i32 len);
```

### log_debug

Log a debug message (only visible at debug log level).

```c
void log_debug(i32 ptr, i32 len);
```

### Example (Rust)

```rust
mod openskills {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn log_info(ptr: i32, len: i32);
        pub fn log_warn(ptr: i32, len: i32);
        pub fn log_error(ptr: i32, len: i32);
        pub fn log_debug(ptr: i32, len: i32);
    }
}

fn log(message: &str) {
    unsafe {
        openskills::log_info(
            message.as_ptr() as i32,
            message.len() as i32
        );
    }
}
```

---

## Time Functions

Always available, no capability required.

### time_now

Get current time as Unix timestamp.

```c
i64 time_now();
```

| Returns | Description |
|---------|-------------|
| i64 | Milliseconds since Unix epoch |

### Example (Rust)

```rust
mod openskills {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn time_now() -> i64;
    }
}

fn get_timestamp() -> i64 {
    unsafe { openskills::time_now() }
}
```

---

## Environment Functions

Requires `capabilities.env_vars` with specific variable names.

### env_get

Get an environment variable value.

```c
i32 env_get(
    i32 key_ptr,
    i32 key_len,
    i32 out_ptr,
    i32 out_cap
);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| key_ptr | i32 | Pointer to variable name |
| key_len | i32 | Length of variable name |
| out_ptr | i32 | Pointer to output buffer |
| out_cap | i32 | Capacity of output buffer |

| Returns | Description |
|---------|-------------|
| >= 0 | Bytes written to buffer |
| -1 | Variable not found |
| -2 | Buffer too small (value in return is required size) |
| -3 | Variable not in allowed list |

### Example (Rust)

```rust
mod openskills {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn env_get(
            key_ptr: i32, key_len: i32,
            out_ptr: i32, out_cap: i32
        ) -> i32;
    }
}

fn get_env(name: &str) -> Option<String> {
    let mut buffer = vec![0u8; 1024];

    let result = unsafe {
        openskills::env_get(
            name.as_ptr() as i32,
            name.len() as i32,
            buffer.as_mut_ptr() as i32,
            buffer.len() as i32
        )
    };

    if result < 0 {
        return None;
    }

    buffer.truncate(result as usize);
    String::from_utf8(buffer).ok()
}

// Usage
let api_key = get_env("API_KEY");
```

### SKILL.md Configuration

```yaml
capabilities:
  env_vars:
    - API_KEY
    - CONFIG_URL
```

---

## HTTP Functions

Requires `capabilities.http: true` and appropriate `network` setting.

### http_get

Perform an HTTP GET request.

```c
i32 http_get(i32 url_ptr, i32 url_len);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| url_ptr | i32 | Pointer to URL string |
| url_len | i32 | Length of URL |

| Returns | Description |
|---------|-------------|
| 0 | Success |
| -1 | Network error |
| -2 | Invalid URL |
| -3 | Timeout |
| -4 | HTTP error (check error message) |

### http_post

Perform an HTTP POST request.

```c
i32 http_post(
    i32 url_ptr, i32 url_len,
    i32 body_ptr, i32 body_len,
    i32 content_type_ptr, i32 content_type_len
);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| url_ptr | i32 | Pointer to URL string |
| url_len | i32 | Length of URL |
| body_ptr | i32 | Pointer to request body |
| body_len | i32 | Length of request body |
| content_type_ptr | i32 | Pointer to Content-Type |
| content_type_len | i32 | Length of Content-Type |

| Returns | Same as http_get |

### http_response_len

Get the length of the last HTTP response body.

```c
i32 http_response_len();
```

| Returns | Description |
|---------|-------------|
| >= 0 | Response body length in bytes |

### http_response_body

Read the HTTP response body into a buffer.

```c
i32 http_response_body(i32 out_ptr, i32 out_cap);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| out_ptr | i32 | Pointer to output buffer |
| out_cap | i32 | Capacity of output buffer |

| Returns | Description |
|---------|-------------|
| >= 0 | Bytes written |
| -1 | No response available |
| -2 | Buffer too small |

### http_response_error

Read the error message if the request failed.

```c
i32 http_response_error(i32 out_ptr, i32 out_cap);
```

| Parameter | Type | Description |
|-----------|------|-------------|
| out_ptr | i32 | Pointer to output buffer |
| out_cap | i32 | Capacity of output buffer |

| Returns | Description |
|---------|-------------|
| >= 0 | Bytes written |
| -1 | No error |

### Example (Rust)

```rust
mod openskills {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn http_get(url_ptr: i32, url_len: i32) -> i32;
        pub fn http_post(
            url_ptr: i32, url_len: i32,
            body_ptr: i32, body_len: i32,
            ct_ptr: i32, ct_len: i32
        ) -> i32;
        pub fn http_response_len() -> i32;
        pub fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;
        pub fn http_response_error(out_ptr: i32, out_cap: i32) -> i32;
    }
}

fn fetch(url: &str) -> Result<String, String> {
    let result = unsafe {
        openskills::http_get(url.as_ptr() as i32, url.len() as i32)
    };

    if result != 0 {
        // Get error message
        let mut error_buf = vec![0u8; 1024];
        let error_len = unsafe {
            openskills::http_response_error(
                error_buf.as_mut_ptr() as i32,
                error_buf.len() as i32
            )
        };

        if error_len > 0 {
            error_buf.truncate(error_len as usize);
            return Err(String::from_utf8_lossy(&error_buf).to_string());
        }
        return Err(format!("HTTP error: {}", result));
    }

    // Get response body
    let len = unsafe { openskills::http_response_len() } as usize;
    let mut buffer = vec![0u8; len];

    unsafe {
        openskills::http_response_body(
            buffer.as_mut_ptr() as i32,
            buffer.len() as i32
        );
    }

    Ok(String::from_utf8_lossy(&buffer).to_string())
}

fn post_json(url: &str, body: &str) -> Result<String, String> {
    let content_type = "application/json";

    let result = unsafe {
        openskills::http_post(
            url.as_ptr() as i32, url.len() as i32,
            body.as_ptr() as i32, body.len() as i32,
            content_type.as_ptr() as i32, content_type.len() as i32
        )
    };

    // ... same response handling as fetch()
}
```

### SKILL.md Configuration

```yaml
capabilities:
  network: outbound    # Required for HTTP
  http: true          # Enable HTTP functions
```

---

## Memory Conventions

### String Passing

Strings are passed as pointer + length pairs:

```
┌────────────────────────────┐
│ Memory                     │
├────────────────────────────┤
│ ...                        │
│ ptr -> "Hello, World!"     │
│        ↑                   │
│        len = 13            │
│ ...                        │
└────────────────────────────┘
```

### Buffer Return Pattern

For functions that write to a buffer:

1. Allocate buffer in WASM memory
2. Pass pointer and capacity
3. Function returns bytes written (or error)
4. Read result from buffer

```rust
// Allocate buffer
let mut buffer = vec![0u8; 1024];

// Call function
let result = unsafe {
    some_function(
        buffer.as_mut_ptr() as i32,
        buffer.len() as i32
    )
};

// Handle result
if result >= 0 {
    buffer.truncate(result as usize);
    // Use buffer...
}
```

---

## Error Handling

### Error Return Values

| Value | Meaning |
|-------|---------|
| 0 | Success |
| -1 | Not found / General error |
| -2 | Buffer too small |
| -3 | Permission denied |
| -4 | Network/IO error |

### Best Practices

```rust
fn safe_env_get(name: &str) -> Result<String, &'static str> {
    let mut buffer = vec![0u8; 4096];

    let result = unsafe {
        openskills::env_get(
            name.as_ptr() as i32,
            name.len() as i32,
            buffer.as_mut_ptr() as i32,
            buffer.len() as i32
        )
    };

    match result {
        n if n >= 0 => {
            buffer.truncate(n as usize);
            Ok(String::from_utf8_lossy(&buffer).to_string())
        }
        -1 => Err("Variable not found"),
        -2 => Err("Buffer too small"),
        -3 => Err("Variable not allowed"),
        _ => Err("Unknown error")
    }
}
```
