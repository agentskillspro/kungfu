# WASM Execution

WebAssembly (WASM) mode provides secure, sandboxed execution for untrusted skills.

## Overview

WASM skills run in an isolated sandbox with explicit capability grants:

```
┌──────────────────┐     ┌──────────────────┐     ┌──────────────────┐
│   OpenSkills     │────▶│  WASM Sandbox    │────▶│     Output       │
│    Runtime       │     │   (wasmtime)     │     │                  │
└──────────────────┘     └──────────────────┘     └──────────────────┘
        │                        ▲
        │   Host Functions       │
        │   ────────────────────▶│
        │   - log_info()         │
        │   - time_now()         │
        │   - http_get()         │
        └────────────────────────┘
```

## Directory Structure

```
my-skill/
├── SKILL.md
└── skill.wasm        # Compiled WebAssembly module
```

## SKILL.md Configuration

```yaml
---
name: my-wasm-skill
description: A secure WASM skill.

runtime:
  type: wasm
  module: skill.wasm         # Module path (default: skill.wasm)
  timeout_ms: 30000          # Execution timeout
  max_memory_mb: 128         # Memory limit
  max_fuel: 10000000         # CPU instruction limit

capabilities:
  network: outbound          # none | outbound | full
  http: true                 # Enable HTTP host functions
  env_vars:                  # Allowed environment variables
    - API_KEY
    - CONFIG_URL
---
```

## Capabilities

Skills must declare required capabilities:

| Capability | Values | Description |
|------------|--------|-------------|
| `network` | `none` | No network access (default) |
| | `outbound` | Can make outbound connections |
| | `full` | Can listen on ports |
| `http` | `true`/`false` | Enable HTTP host functions |
| `env_vars` | string[] | Allowed environment variables |

### Security Implications

| Capability | Risk Level | Use Case |
|------------|------------|----------|
| `network: none` | Safe | Pure computation |
| `network: outbound` | Medium | API clients |
| `network: full` | High | Servers (rare) |
| `http: true` | Medium | Web requests |
| `env_vars: [...]` | Controlled | Configuration |

## Resource Limits

### Memory

```yaml
runtime:
  max_memory_mb: 128    # Maximum 128 MB
```

The WASM module cannot allocate more than this limit.

### CPU (Fuel)

```yaml
runtime:
  max_fuel: 10000000    # ~10 million instructions
```

Fuel metering limits CPU usage. Approximate costs:

| Operation | Fuel Cost |
|-----------|-----------|
| Simple instruction | 1 |
| Memory access | 1 |
| Function call | 10 |
| Host function call | 100 |

### Timeout

```yaml
runtime:
  timeout_ms: 30000     # 30 second timeout
```

Execution is terminated if it exceeds the timeout.

## Host Functions

WASM modules can import functions from the `openskills` namespace.

### Logging

```rust
extern "C" {
    fn log_info(ptr: i32, len: i32);
    fn log_warn(ptr: i32, len: i32);
    fn log_error(ptr: i32, len: i32);
    fn log_debug(ptr: i32, len: i32);
}
```

### Time

```rust
extern "C" {
    /// Returns milliseconds since Unix epoch
    fn time_now() -> i64;
}
```

### Environment Variables

```rust
extern "C" {
    /// Get environment variable value
    /// Returns: bytes written, -1 if not found, -2 if buffer too small
    fn env_get(
        key_ptr: i32, key_len: i32,
        out_ptr: i32, out_cap: i32
    ) -> i32;
}
```

Only variables listed in `capabilities.env_vars` are accessible.

### HTTP Functions

Requires `capabilities.http: true`:

```rust
extern "C" {
    /// Perform HTTP GET request
    /// Returns: 0 on success, negative on error
    fn http_get(url_ptr: i32, url_len: i32) -> i32;

    /// Perform HTTP POST request
    fn http_post(
        url_ptr: i32, url_len: i32,
        body_ptr: i32, body_len: i32,
        content_type_ptr: i32, content_type_len: i32
    ) -> i32;

    /// Get response body length
    fn http_response_len() -> i32;

    /// Read response body into buffer
    fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;

    /// Read error message if request failed
    fn http_response_error(out_ptr: i32, out_cap: i32) -> i32;
}
```

## Building WASM Skills

### Rust

```rust
// Cargo.toml
[package]
name = "my-skill"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

// src/lib.rs
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

#[derive(Deserialize)]
struct Input {
    message: String,
}

#[derive(Serialize)]
struct Output {
    echo: String,
    length: usize,
}

#[no_mangle]
pub extern "C" fn _start() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();

    let data: Input = serde_json::from_str(&input).unwrap();

    let output = Output {
        length: data.message.len(),
        echo: data.message,
    };

    let result = serde_json::to_string(&output).unwrap();
    io::stdout().write_all(result.as_bytes()).unwrap();
}
```

Build:

```bash
rustup target add wasm32-wasi
cargo build --release --target wasm32-wasi
cp target/wasm32-wasi/release/my_skill.wasm skill.wasm
```

### AssemblyScript

```typescript
// assembly/index.ts
import { JSON } from "assemblyscript-json";

export function main(): void {
  // Read stdin
  const input = readStdin();
  const data = JSON.parse(input);

  const message = data.getString("message");

  // Create output
  const output = new JSON.Obj();
  output.set("echo", message);
  output.set("length", message!.length);

  // Write stdout
  writeStdout(output.stringify());
}
```

### C/C++

```c
// skill.c
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main() {
    char input[4096];
    fgets(input, sizeof(input), stdin);

    // Parse and process...

    printf("{\"echo\": \"Hello\", \"length\": 5}");
    return 0;
}
```

Build with WASI SDK:

```bash
$WASI_SDK/bin/clang --sysroot=$WASI_SDK/share/wasi-sysroot \
    -o skill.wasm skill.c
```

## Using Host Functions (Rust)

### Logging

```rust
mod host {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn log_info(ptr: i32, len: i32);
    }
}

fn log(message: &str) {
    unsafe {
        host::log_info(message.as_ptr() as i32, message.len() as i32);
    }
}
```

### HTTP Request

```rust
mod host {
    #[link(wasm_import_module = "openskills")]
    extern "C" {
        pub fn http_get(url_ptr: i32, url_len: i32) -> i32;
        pub fn http_response_len() -> i32;
        pub fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;
    }
}

fn fetch(url: &str) -> Result<String, &'static str> {
    unsafe {
        let result = host::http_get(url.as_ptr() as i32, url.len() as i32);
        if result < 0 {
            return Err("HTTP request failed");
        }

        let len = host::http_response_len() as usize;
        let mut buffer = vec![0u8; len];
        host::http_response_body(buffer.as_mut_ptr() as i32, len as i32);

        Ok(String::from_utf8_lossy(&buffer).to_string())
    }
}
```

## Debugging

### View Logs

WASM logs appear in the runtime output:

```bash
openskills serve --log-level debug
```

### Test Locally

```bash
# Run with wasmtime directly
wasmtime --dir=. skill.wasm < input.json

# Or via openskills
openskills run my-skill --input '{"message": "test"}'
```

### Inspect Module

```bash
# List exports
wasm-objdump -x skill.wasm | grep -A5 "Export"

# List imports
wasm-objdump -x skill.wasm | grep -A10 "Import"
```
