# WASM Execution

WASM (WebAssembly) execution provides secure, sandboxed skill execution. Skills run in isolated environments with configurable capabilities, memory limits, and CPU metering.

## Why WASM

| Concern | Script Mode | WASM Mode |
|---------|-------------|-----------|
| Isolation | None (full host access) | Complete sandbox |
| Dependencies | Requires host packages | Self-contained |
| Portability | Platform-dependent | Run anywhere |
| Resource limits | OS-level only | Fine-grained control |
| Untrusted code | Not safe | Safe to execute |

## How It Works

```
┌─────────────────────────────────────────────────────────────┐
│                     OpenSkills Runtime                       │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│   Input JSON ──► skill.execute(input)                       │
│                        │                                     │
│   ┌────────────────────▼─────────────────────────────────┐  │
│   │              WASM Sandbox (Wasmtime)                  │  │
│   │  ┌─────────────────────────────────────────────────┐ │  │
│   │  │                  skill.wasm                      │ │  │
│   │  │                                                  │ │  │
│   │  │  Memory: 128MB max    CPU: Fuel metered         │ │  │
│   │  │  Network: Capability  Filesystem: None          │ │  │
│   │  └─────────────────────────────────────────────────┘ │  │
│   │                                                       │  │
│   │  Host Functions:                                      │  │
│   │    • log_info, log_warn, log_error, log_debug        │  │
│   │    • time_now                                         │  │
│   │    • env_get (allowed vars only)                      │  │
│   │    • http_get, http_post (if enabled)                 │  │
│   └───────────────────────────────────────────────────────┘  │
│                        │                                     │
│   Output JSON ◄────────┘                                    │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

## Creating WASM Skills

### Skill Structure

```
my-wasm-skill/
├── SKILL.md
└── skill.wasm          # Compiled WebAssembly module
```

### SKILL.md Configuration

```yaml
---
name: my-wasm-skill
description: A sandboxed skill that processes data securely

runtime:
  type: wasm
  module: skill.wasm       # Default, can be omitted
  timeout_ms: 30000        # 30 second timeout
  max_memory_mb: 128       # 128MB memory limit

capabilities:
  network: outbound        # none | outbound | full
  http: true               # Enable HTTP host functions
  env_vars:                # Allowed environment variables
    - API_KEY
    - CONFIG_VALUE
---

# My WASM Skill

Instructions...
```

## Writing WASM Modules

### Rust Example

```rust
// Cargo.toml
// [lib]
// crate-type = ["cdylib"]
//
// [dependencies]
// serde = { version = "1", features = ["derive"] }
// serde_json = "1"

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Input {
    message: String,
}

#[derive(Serialize)]
struct Output {
    echo: String,
    length: usize,
}

// Import host functions
extern "C" {
    fn log_info(ptr: i32, len: i32);
}

fn log(msg: &str) {
    unsafe {
        log_info(msg.as_ptr() as i32, msg.len() as i32);
    }
}

// Main entry point - called by runtime
#[no_mangle]
pub extern "C" fn execute(input_ptr: i32, input_len: i32) -> i64 {
    // Read input from memory
    let input_bytes = unsafe {
        std::slice::from_raw_parts(input_ptr as *const u8, input_len as usize)
    };

    let input: Input = match serde_json::from_slice(input_bytes) {
        Ok(i) => i,
        Err(e) => {
            let error = format!("{{\"error\": \"{}\"}}", e);
            return pack_result(error.as_ptr() as i32, error.len() as i32);
        }
    };

    log(&format!("Processing: {}", input.message));

    let output = Output {
        echo: input.message.clone(),
        length: input.message.len(),
    };

    let output_json = serde_json::to_string(&output).unwrap();
    pack_result(output_json.as_ptr() as i32, output_json.len() as i32)
}

// Pack pointer and length into i64 for return
fn pack_result(ptr: i32, len: i32) -> i64 {
    ((ptr as i64) << 32) | (len as i64 & 0xFFFFFFFF)
}

// Memory allocation for input
#[no_mangle]
pub extern "C" fn allocate(size: i32) -> i32 {
    let mut buf = Vec::with_capacity(size as usize);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr as i32
}
```

Build:
```bash
cargo build --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/my_skill.wasm skill.wasm
```

### AssemblyScript Example

```typescript
// assembly/index.ts
import { JSON } from "assemblyscript-json";

// Host function imports
@external("openskills", "log_info")
declare function log_info(ptr: i32, len: i32): void;

@external("openskills", "time_now")
declare function time_now(): i64;

function log(msg: string): void {
    const encoded = String.UTF8.encode(msg);
    log_info(changetype<i32>(encoded), encoded.byteLength);
}

export function execute(inputPtr: i32, inputLen: i32): i64 {
    // Read input
    const inputBytes = new Uint8Array(inputLen);
    memory.copy(changetype<i32>(inputBytes.buffer), inputPtr, inputLen);
    const inputStr = String.UTF8.decode(inputBytes.buffer);

    // Parse JSON
    const input = <JSON.Obj>JSON.parse(inputStr);
    const message = input.getString("message");

    log("Processing message");

    // Create output
    const output = new JSON.Obj();
    output.set("echo", message ? message.valueOf() : "");
    output.set("timestamp", time_now());

    const outputStr = output.stringify();
    const outputBytes = String.UTF8.encode(outputStr);

    // Return packed pointer + length
    const ptr = changetype<i32>(outputBytes);
    const len = outputBytes.byteLength;
    return (i64(ptr) << 32) | i64(len);
}

export function allocate(size: i32): i32 {
    return heap.alloc(size) as i32;
}
```

## Host Functions

WASM modules can import these functions from the `openskills` namespace:

### Logging

```rust
extern "C" {
    /// Log at INFO level
    fn log_info(ptr: i32, len: i32);

    /// Log at WARN level
    fn log_warn(ptr: i32, len: i32);

    /// Log at ERROR level
    fn log_error(ptr: i32, len: i32);

    /// Log at DEBUG level
    fn log_debug(ptr: i32, len: i32);
}
```

### Time

```rust
extern "C" {
    /// Current time in milliseconds since Unix epoch
    fn time_now() -> i64;
}
```

### Environment Variables

```rust
extern "C" {
    /// Get environment variable value
    /// Returns: bytes written, -1 if not found, -2 if buffer too small
    fn env_get(
        key_ptr: i32,
        key_len: i32,
        out_ptr: i32,
        out_cap: i32
    ) -> i32;
}
```

Only variables listed in `capabilities.env_vars` are accessible.

### HTTP (requires `capabilities.http: true`)

```rust
extern "C" {
    /// Perform HTTP GET request
    /// Returns: 0 on success, negative on error
    fn http_get(url_ptr: i32, url_len: i32) -> i32;

    /// Perform HTTP POST request
    fn http_post(
        url_ptr: i32,
        url_len: i32,
        body_ptr: i32,
        body_len: i32,
        content_type_ptr: i32,
        content_type_len: i32
    ) -> i32;

    /// Get response body length
    fn http_response_len() -> i32;

    /// Read response body into buffer
    fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;

    /// Read error message if request failed
    fn http_response_error(out_ptr: i32, out_cap: i32) -> i32;
}
```

## Resource Limits

### Memory

```yaml
runtime:
  max_memory_mb: 128    # Default: 128MB
```

If exceeded, the skill terminates with an out-of-memory error.

### CPU (Fuel Metering)

Every WASM instruction consumes "fuel". When fuel runs out, execution stops:

```json
{
  "status": "error",
  "error": "Fuel exhausted",
  "metadata": {
    "fuel_consumed": 10000000
  }
}
```

Configure via server or per-request:
```bash
openskills serve --max-fuel 50000000
```

### Timeout

```yaml
runtime:
  timeout_ms: 30000     # Default: 30 seconds
```

## Capabilities

### Network Access

| Level | Description |
|-------|-------------|
| `none` | No network access (default) |
| `outbound` | Can make outbound HTTP requests |
| `full` | Full network access (future) |

### Environment Variables

Only explicitly allowed variables are accessible:

```yaml
capabilities:
  env_vars:
    - API_KEY           # skill.wasm can read $API_KEY
    - DATABASE_URL      # skill.wasm can read $DATABASE_URL
```

Attempting to read other variables returns "not found".

## Execution Response

```json
{
  "status": "ok",
  "output": {
    "echo": "Hello",
    "length": 5
  },
  "metadata": {
    "duration_ms": 12,
    "fuel_consumed": 45231,
    "memory_used_mb": 2
  }
}
```

## Debugging

Enable debug logging:
```bash
RUST_LOG=debug openskills serve --skills-dir ./skills
```

Use `log_debug` in your WASM module:
```rust
log_debug("Variable x = 42");
```

Logs appear in server output and execution metadata.
