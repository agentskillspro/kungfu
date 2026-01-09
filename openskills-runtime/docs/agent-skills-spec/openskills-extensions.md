# OpenSkills Extensions

This document describes features that go beyond the Agent Skills specification, providing additional value for security, performance, and developer experience.

## Overview

OpenSkills extends the Agent Skills spec with:

| Extension | Purpose |
|-----------|---------|
| **WASM Sandboxing** | Secure isolated execution |
| **Resource Limits** | CPU, memory, and timeout controls |
| **Dual Runtime** | Both scripts and WASM support |
| **Multi-Provider** | Works with any LLM |
| **Hot Reload** | Automatic skill refresh |
| **Version Management** | Skill versioning with timestamps |
| **Container Persistence** | Stateful multi-turn workflows |
| **Dependency Detection** | Auto-detect Python/system deps |

---

## WASM Sandboxing

### Overview

OpenSkills can execute skills in WebAssembly (WASM) sandboxes using [Wasmtime](https://wasmtime.dev/). This provides:

- **Isolation**: Skills run in a secure sandbox
- **Resource control**: CPU and memory limits enforced
- **Portability**: Same binary runs everywhere
- **Safety**: No access to host filesystem or network by default

### Configuration

```yaml
runtime:
  type: wasm
  module: skill.wasm           # Path to WASM module
  timeout_ms: 30000            # 30 second timeout
  max_memory_mb: 128           # 128 MB memory limit
```

### Capabilities

Control what the WASM module can access:

```yaml
capabilities:
  network: none                # none | outbound | full
  http: false                  # Enable HTTP host functions
  filesystem:                  # Read-only paths
    - /data
  env_vars:                    # Allowed environment variables
    - API_KEY
    - DATABASE_URL
```

### Building WASM Skills

Skills can be compiled to WASM from:
- Rust (via `wasm32-wasi` target)
- Go (via TinyGo)
- C/C++ (via Emscripten)
- AssemblyScript

```bash
# Rust example
cargo build --target wasm32-wasi --release
cp target/wasm32-wasi/release/skill.wasm ./my-skill/
```

---

## Resource Limits

### CPU Fuel

WASM execution is metered using "fuel" - a measure of computational work.

```yaml
runtime:
  max_fuel: 10000000           # Maximum fuel units
```

**Behavior:**
- Each WASM instruction consumes fuel
- Execution stops when fuel is exhausted
- Prevents infinite loops and excessive computation

### Memory Limits

```yaml
runtime:
  max_memory_mb: 128           # Maximum memory allocation
```

**Behavior:**
- WASM module cannot allocate beyond this limit
- Memory is released after execution
- Prevents memory exhaustion attacks

### Timeout

```yaml
runtime:
  timeout_ms: 30000            # Execution timeout
```

**Behavior:**
- Execution is terminated after timeout
- Applies to both scripts and WASM
- Returns timeout error to caller

### Request-Level Overrides

Limits can be overridden per-request:

```json
{
  "skill_name": "my-skill",
  "arguments": {...},
  "resource_limits": {
    "max_memory_mb": 256,
    "max_fuel": 20000000
  },
  "timeout_ms": 60000
}
```

---

## Dual Runtime

OpenSkills supports both script execution (Claude-compatible) and WASM sandboxing.

### Runtime Priority

1. **Check for `scripts/`** - If exists with `.py` or `.sh` files → Script runtime
2. **Check for `skill.wasm`** - If exists → WASM runtime
3. **Neither** → Instructions-only

### When to Use Scripts

- Rapid development
- Complex dependencies (NumPy, Pandas)
- System tool integration
- Full Claude compatibility

### When to Use WASM

- Untrusted code execution
- Resource-limited environments
- Security-sensitive applications
- Cross-platform deployment

---

## Multi-Provider Support

OpenSkills works with any OpenAI-compatible API.

### Supported Providers

| Provider | Configuration |
|----------|---------------|
| OpenAI | `OPENAI_API_KEY` |
| Azure OpenAI | `AZURE_OPENAI_ENDPOINT` |
| Anthropic | Via OpenAI-compatible proxy |
| Ollama | `http://localhost:11434/v1` |
| vLLM | Any OpenAI-compatible endpoint |
| llamafile | `http://localhost:8080/v1` |

### Integration Example

```python
import openai

# Configure for any provider
client = openai.OpenAI(
    base_url="http://localhost:8400/v1",  # OpenSkills endpoint
    api_key="not-needed"
)

# Skills appear as tools
response = client.chat.completions.create(
    model="gpt-4",
    messages=[{"role": "user", "content": "Process this data"}],
    tools=get_skill_tools()
)
```

---

## Hot Reload

### Overview

OpenSkills can automatically reload skills when files change.

### Enabling

```bash
openskills serve --hot-reload
```

### Behavior

- Watches `skills/` directory for changes
- Reloads modified skills automatically
- No server restart required
- Immediate effect on next execution

### Use Cases

- Local development
- Skill debugging
- Rapid iteration

---

## Version Management

### Overview

OpenSkills tracks skill versions using epoch timestamps, compatible with Claude's versioning API.

### Creating Versions

```bash
# Via API
curl -X POST http://localhost:8400/v1/skills/my-skill/versions \
  -H "Content-Type: application/json" \
  -d '{"changelog": "Added new feature"}'
```

### Listing Versions

```bash
curl http://localhost:8400/v1/skills/my-skill/versions
```

**Response:**
```json
{
  "versions": [
    {
      "skill_name": "my-skill",
      "version": "1736438400000",
      "content_hash": "abc123...",
      "created_at": "2025-01-09T12:00:00Z",
      "changelog": "Added new feature"
    }
  ]
}
```

### Version Format

Versions use epoch timestamps (milliseconds since Unix epoch):
- `1736438400000` = 2025-01-09 12:00:00 UTC
- Lexicographically sortable
- Compatible with Claude's version format

---

## Container Persistence

### Overview

Containers enable stateful multi-turn workflows where state is preserved across requests.

### Creating a Container

```json
POST /v1/skills/execute
{
  "skill_name": "data-processor",
  "arguments": {"data": "..."},
  "container": {
    "skills": ["data-processor", "chart-generator"]
  }
}
```

**Response:**
```json
{
  "status": "ok",
  "output": {...},
  "container": {
    "id": "cnt_01HX5K8V9M2N3P4Q5R6S7T8U9V",
    "expires_at": "2025-01-10T12:00:00Z"
  }
}
```

### Reusing a Container

```json
POST /v1/skills/execute
{
  "skill_name": "chart-generator",
  "arguments": {"format": "png"},
  "container": {
    "id": "cnt_01HX5K8V9M2N3P4Q5R6S7T8U9V"
  }
}
```

### Container State

**Persisted:**
- Files created by skills
- Environment variables set during execution
- Execution history

**Not Persisted:**
- WASM module instances
- Network connections
- Process handles

### Container Lifecycle

```
Request without container.id
        │
        ▼
   Create new container
        │
        ▼
   Execute skill in context ──▶ Return container ID
        │
        ▼
Request WITH container.id
        │
        ▼
   Load container state
        │
        ▼
   Execute skill with preserved state
        │
        ▼
   TTL expires ──▶ Auto-delete
```

---

## Dependency Detection

### Overview

OpenSkills automatically detects script dependencies.

### Python Detection

Detects `import` statements:

```python
import requests          # Detected: python:requests
from pandas import DataFrame  # Detected: python:pandas
import numpy as np       # Detected: python:numpy
```

**Standard Library Excluded:**
- `os`, `sys`, `json`, `re`, etc. not flagged

### Bash Detection

Detects common tools:

```bash
curl -s https://api.example.com  # Detected: system:curl
jq '.data'                       # Detected: system:jq
git status                       # Detected: system:git
```

### Validation Output

```bash
openskills validate ./my-skill

# Output:
# Dependencies: python:requests, python:pandas, system:curl
```

### Dependency Checking

```bash
# Check if dependencies are available
openskills check-deps ./my-skill

# Output:
# [OK] python:requests - installed
# [MISSING] python:pandas - not installed
# [OK] system:curl - available
```

---

## Implementation Reference

| Extension | Implementation File |
|-----------|---------------------|
| WASM Sandboxing | `src/runtime.rs` |
| Resource Limits | `src/skill.rs:RuntimeSpec` |
| Dual Runtime | `src/skill.rs:LoadedSkill::from_dir()` |
| Hot Reload | `src/registry.rs` |
| Version Management | `src/version.rs` |
| Container Persistence | `src/container.rs` |
| Dependency Detection | `src/skill.rs:detect_dependencies()` |
