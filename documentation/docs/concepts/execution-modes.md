# Execution Modes

OpenSkills supports two execution modes: Script and WASM. Each has different trade-offs.

## Comparison

| Aspect | Script Mode | WASM Mode |
|--------|-------------|-----------|
| **Security** | Runs on host | Fully sandboxed |
| **Performance** | Native speed | Near-native |
| **Dependencies** | Requires Python/Bash | Self-contained |
| **Capabilities** | Full system access | Capability-limited |
| **Use Case** | Development, trusted skills | Production, untrusted skills |
| **Portability** | Needs runtime installed | Works anywhere |

## Script Mode

Scripts run directly on the host system, just like Claude Code executes skills.

### How It Works

```
┌──────────────────┐     ┌──────────────────┐     ┌──────────────────┐
│   OpenSkills     │────▶│  Python/Bash     │────▶│     Output       │
│    Runtime       │     │    Process       │     │                  │
└──────────────────┘     └──────────────────┘     └──────────────────┘
        │                        │
        │    SKILL_INPUT env     │
        │    SKILL_NAME env      │
        │    SKILL_PATH env      │
        └────────────────────────┘
```

### Directory Structure

```
my-skill/
├── SKILL.md
└── scripts/
    └── main.py    # Entry point
```

### Environment Variables

Scripts receive input via environment variables:

| Variable | Description |
|----------|-------------|
| `SKILL_INPUT` | JSON string of input arguments |
| `SKILL_NAME` | Name of the executing skill |
| `SKILL_PATH` | Absolute path to skill directory |

### Python Example

```python
#!/usr/bin/env python3
import json
import os
import sys

def main():
    # Read input from environment or stdin
    input_json = os.environ.get('SKILL_INPUT')
    if not input_json:
        input_json = sys.stdin.read()

    data = json.loads(input_json) if input_json else {}

    # Process
    message = data.get('message', 'Hello')
    result = {"echo": message, "length": len(message)}

    # Output JSON to stdout
    print(json.dumps(result))

if __name__ == '__main__':
    main()
```

### Bash Example

```bash
#!/bin/bash
set -e

# Read input
INPUT="${SKILL_INPUT:-$(cat)}"

# Parse with jq
MESSAGE=$(echo "$INPUT" | jq -r '.message // "Hello"')

# Output JSON
echo "{\"echo\": \"$MESSAGE\", \"length\": ${#MESSAGE}}"
```

### Dependency Detection

The runtime analyzes scripts to detect dependencies:

```bash
openskills info my-skill
```

```
Skill: my-skill
Execution Mode: script

Dependencies detected:
  Python packages:
    - requests (import requests)
    - pandas (import pandas as pd)
  System commands:
    - jq (used in script)
    - curl (used in script)
```

### Security Considerations

!!! warning "Script Mode Runs with Full Privileges"
    Scripts have the same access as the runtime process. Only use script mode for:

    - Skills you've written yourself
    - Skills from trusted sources
    - Development and testing

## WASM Mode

WebAssembly modules run in a secure sandbox with explicit capability grants.

### How It Works

```
┌──────────────────┐     ┌──────────────────┐     ┌──────────────────┐
│   OpenSkills     │────▶│  WASM Sandbox    │────▶│     Output       │
│    Runtime       │     │   (wasmtime)     │     │                  │
└──────────────────┘     └──────────────────┘     └──────────────────┘
        │                        │
        │    Host functions      │
        │    - log_info()        │
        │    - time_now()        │
        │    - http_get()        │
        └────────────────────────┘
```

### Directory Structure

```
my-skill/
├── SKILL.md
└── skill.wasm    # Compiled WebAssembly module
```

### Capabilities

WASM skills must declare required capabilities:

```yaml
capabilities:
  network: outbound    # Can make outbound requests
  http: true          # HTTP host functions enabled
  env_vars:           # Can read these env vars
    - API_KEY
```

| Capability | Description | Security Impact |
|------------|-------------|-----------------|
| `network: none` | No network access | Safest |
| `network: outbound` | Can connect out | Medium risk |
| `network: full` | Can listen on ports | High risk |
| `http: true` | HTTP helper functions | Requires network |
| `env_vars: [...]` | Read specific vars | Controlled exposure |

### Host Functions

WASM modules can import functions from the `openskills` module:

```rust
// Logging
extern "C" {
    fn log_info(ptr: i32, len: i32);
    fn log_warn(ptr: i32, len: i32);
    fn log_error(ptr: i32, len: i32);
}

// Time
extern "C" {
    fn time_now() -> i64;  // Unix timestamp in ms
}

// Environment
extern "C" {
    fn env_get(key_ptr: i32, key_len: i32,
               out_ptr: i32, out_cap: i32) -> i32;
}

// HTTP (requires http: true)
extern "C" {
    fn http_get(url_ptr: i32, url_len: i32) -> i32;
    fn http_post(url_ptr: i32, url_len: i32,
                 body_ptr: i32, body_len: i32,
                 ct_ptr: i32, ct_len: i32) -> i32;
    fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;
}
```

### Resource Limits

WASM execution is resource-limited:

```yaml
runtime:
  timeout_ms: 30000      # 30 second timeout
  max_memory_mb: 128     # 128 MB memory limit
  max_fuel: 10000000     # ~10M instructions
```

### Building WASM Skills

Example using Rust:

```rust
// src/lib.rs
use std::io::{self, Read, Write};

#[no_mangle]
pub extern "C" fn _start() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();

    let data: serde_json::Value = serde_json::from_str(&input).unwrap();
    let message = data["message"].as_str().unwrap_or("Hello");

    let result = serde_json::json!({
        "echo": message,
        "length": message.len()
    });

    io::stdout().write_all(result.to_string().as_bytes()).unwrap();
}
```

Build:

```bash
cargo build --release --target wasm32-wasi
cp target/wasm32-wasi/release/my_skill.wasm skill.wasm
```

## Choosing a Mode

### Use Script Mode When:

- Developing and testing skills
- Running your own trusted skills
- Needing complex dependencies (ML libraries, etc.)
- Performance is critical
- Integrating with system tools

### Use WASM Mode When:

- Running untrusted or community skills
- Deploying in production
- Need consistent cross-platform behavior
- Security isolation is required
- Want portable, self-contained skills
