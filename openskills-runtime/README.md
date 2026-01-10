# OpenSkills Runtime

**100% Agent Skills Spec Compatible** | [Spec Documentation](docs/agent-skills-spec/README.md)

A runtime for executing [Agent Skills](https://agentskills.io) (Claude Skills) with any LLM. Supports both native script execution (Python/Bash) and secure WASM sandboxing.

## Claude Skills Compatibility

OpenSkills Runtime provides **full compatibility** with Claude Skills:
- **Same SKILL.md format**: YAML frontmatter with `name` and `description`
- **Native script execution**: Python and Bash scripts run directly (like Claude Code)
- **Dependency detection**: Automatically identifies required Python packages and system commands
- **WASM sandboxing**: Optional secure execution for untrusted skills

### Two Execution Modes

| Mode | Use Case | Security | Dependencies |
|------|----------|----------|--------------|
| **Script** (Claude Skills native) | Local development, trusted skills | Scripts run directly on host | Requires Python/Bash on system |
| **WASM** (OpenSkills extension) | Production, untrusted skills | Fully sandboxed, capability-based | Self-contained, no host dependencies |

The runtime auto-detects the mode: if a `scripts/` directory exists, it runs as Script mode; if `skill.wasm` exists, it runs as WASM mode.

## Features

- **Full Claude Skills Format**: Compatible SKILL.md with YAML frontmatter
- **Native Script Execution**: Python and Bash scripts run directly on the host
- **Dependency Detection**: Parses Python imports and Bash commands to show required dependencies
- **WASM Sandboxing**: Optional secure execution in isolated WebAssembly modules
- **Resource Limits**: Configurable CPU (fuel metering), memory, and timeout limits
- **Hot Reload**: Automatic skill reloading during development
- **REST API**: HTTP API for skill discovery and execution
- **Interactive TUI**: Terminal UI demo with chat and skill execution
- **TLS/HTTPS**: Built-in TLS support for secure connections
- **API Key Auth**: Optional API key authentication for protected endpoints
- **Single Binary**: No runtime dependencies, works on Linux, macOS, and Windows

## Quick Start

```bash
# Download the binary (or build from source)
./openskills serve --skills-dir ./skills --port 8400

# With TLS (HTTPS)
./openskills serve --tls-cert cert.pem --tls-key key.pem

# With API key authentication
./openskills serve --api-key my-secret-key

# Production setup (TLS + auth + rate limiting)
./openskills serve --tls-cert cert.pem --tls-key key.pem --api-key my-secret-key --rate-limit 100
```

## Interactive TUI Demo

The runtime includes an interactive terminal UI that showcases skill discovery, execution, and LLM-powered chat with automatic skill invocation.

```bash
# Run in mock mode (no API key required - great for demos)
./openskills tui --mock

# Run with real OpenAI API
export OPENAI_API_KEY=sk-...
./openskills tui --skills-dir ./skills

# Specify a different model
./openskills tui --model gpt-4o
```

### TUI Features

| Tab | Description |
|-----|-------------|
| **Chat** (1) | Interactive conversation with LLM - skills are automatically invoked based on context |
| **Skills** (2) | Browse available skills, view details, and execute with JSON input |

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `1` / `2` | Switch between Chat and Skills tabs |
| `i` | Enter input mode (start typing) |
| `Enter` | Send message / Execute skill |
| `Esc` | Exit input mode / Close executor |
| `↑` / `↓` | Navigate skills list or scroll chat |
| `q` | Quit |

### Mock Mode

When running with `--mock`, the TUI simulates LLM responses and demonstrates skill invocation without requiring an API key. Try these prompts:
- "Echo hello world" - triggers the echo skill
- "What skills are available?" - lists available skills
- "Calculate 2 + 2" - demonstrates skill execution

## Skill Format (Claude Skills Compatible)

Skills are directories containing a `SKILL.md` file with YAML frontmatter.

### Script-Based Skills (Claude Skills Native)

```
my-skill/
├── SKILL.md           # Required: YAML frontmatter + markdown docs
└── scripts/           # Scripts directory triggers Script mode
    └── main.py        # Python script (or .sh for Bash)
```

**SKILL.md (minimal Claude Skills format):**
```yaml
---
name: my-skill
description: What this skill does. Use when you need to...
---

# My Skill

Instructions and documentation for the skill...
```

**scripts/main.py:**
```python
#!/usr/bin/env python3
import json, os, sys

# Read input from SKILL_INPUT env var or stdin
input_json = os.environ.get('SKILL_INPUT') or sys.stdin.read()
data = json.loads(input_json) if input_json else {}

# Process and output JSON
result = {"greeting": f"Hello, {data.get('name', 'World')}!"}
print(json.dumps(result))
```

### WASM-Based Skills (OpenSkills Sandboxed)

```
my-skill/
├── SKILL.md           # Required: YAML frontmatter + markdown docs
└── skill.wasm         # Compiled WASM module triggers WASM mode
```

**SKILL.md (with OpenSkills extensions):**
```yaml
---
# === Claude Skills Standard Fields ===
name: my-skill
description: What this skill does. Use when you need to...

# === OpenSkills Runtime Extensions (optional) ===
runtime:
  type: wasm
  module: skill.wasm           # Main WASM module (default: skill.wasm)
  timeout_ms: 30000
  max_memory_mb: 128

capabilities:
  network: outbound            # none | outbound | full
  http: true                   # Enable HTTP host functions
  env_vars:                    # Allowed environment variables
    - API_KEY

input_schema:
  type: object
  properties:
    message:
      type: string
  required: [message]
---

# My Skill

Instructions and documentation for the skill...
```

### Field Reference

| Field | Required | Description |
|-------|----------|-------------|
| `name` | Yes | Skill identifier (lowercase, hyphens, max 64 chars) |
| `description` | Yes | What the skill does (max 1024 chars) |
| `runtime.type` | No | Runtime type: `wasm` (default) |
| `runtime.module` | No | Main WASM module path (default: `skill.wasm`) |
| `runtime.timeout_ms` | No | Execution timeout (default: 30000) |
| `runtime.max_memory_mb` | No | Memory limit (default: 128) |
| `capabilities.network` | No | Network access: `none`, `outbound`, `full` |
| `capabilities.http` | No | Enable HTTP host functions |
| `capabilities.env_vars` | No | Allowed environment variables |
| `input_schema` | No | JSON Schema for input validation |
| `output_schema` | No | JSON Schema for output documentation |

### Script Environment Variables

When executing scripts, the runtime sets these environment variables:

| Variable | Description |
|----------|-------------|
| `SKILL_INPUT` | JSON string of input arguments |
| `SKILL_NAME` | Name of the skill being executed |
| `SKILL_PATH` | Absolute path to the skill directory |

Scripts can also read input from stdin (same JSON as `SKILL_INPUT`).

## API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/v1/skills` | GET | List available skills |
| `/v1/skills/execute` | POST | Execute a skill |
| `/v1/skills/content` | GET | Get skill content (SKILL.md) |
| `/health` | GET | Health check |

### Execute a Skill

```bash
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{
    "skill_name": "echo-test",
    "arguments": {"message": "Hello, OpenSkills!"}
  }'
```

Response:
```json
{
  "status": "ok",
  "output": {
    "echo": "Hello, OpenSkills!",
    "length": 18
  },
  "metadata": {
    "duration_ms": 5,
    "fuel_consumed": 1234
  }
}
```

## Building from Source

```bash
# Development build
cargo build

# Release build
cargo build --release

# Cross-compile for Linux ARM64
cargo build --release --target aarch64-unknown-linux-gnu
```

## Host Functions

Skills can import functions from the `openskills` module:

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
    fn time_now() -> i64;  // Milliseconds since Unix epoch
}
```

### Environment Variables

```rust
extern "C" {
    // Returns: length written, -1 if not found, -2 if buffer too small
    fn env_get(key_ptr: i32, key_len: i32, out_ptr: i32, out_cap: i32) -> i32;
}
```

### HTTP Requests

```rust
extern "C" {
    fn http_get(url_ptr: i32, url_len: i32) -> i32;
    fn http_post(url_ptr: i32, url_len: i32, body_ptr: i32, body_len: i32,
                 content_type_ptr: i32, content_type_len: i32) -> i32;
    fn http_response_len() -> i32;
    fn http_response_body(out_ptr: i32, out_cap: i32) -> i32;
    fn http_response_error(out_ptr: i32, out_cap: i32) -> i32;
}
```

## Configuration

Create `openskills.toml`:

```toml
[server]
host = "127.0.0.1"
port = 8400

[runtime]
max_memory_mb = 128
max_fuel = 10000000
timeout_ms = 30000

[policy]
allow_all = true
```

## Authentication

When `--api-key` is set, all `/v1/*` endpoints require the `X-API-Key` header:

```bash
curl -H "X-API-Key: my-secret-key" http://localhost:8400/v1/skills
```

## Rate Limiting

```bash
./openskills serve --rate-limit 100 --rate-limit-burst 25
```

## Prometheus Metrics

```bash
./openskills serve --metrics
# Metrics at /metrics
```

## Audit Logging

```bash
./openskills serve --audit-file /var/log/openskills/audit.log
```

## CLI Commands

```bash
openskills serve [OPTIONS]           # Start the server
openskills tui [OPTIONS]             # Launch interactive TUI demo
openskills run <skill> --input '{}'  # Execute a skill directly
openskills validate <path>           # Validate skill SKILL.md
openskills doctor                    # Check system health
openskills info <skill>              # Show skill details
```

## Package Manager & Registries

OpenSkills includes a built-in package manager for discovering, installing, and managing skills from registries.

### Quick Start

```bash
# Update skill index from all registries
openskills update

# Search for skills
openskills search calculator

# Install a skill
openskills install calculator

# List installed skills
openskills list
```

### GitHub Tap (Homebrew-style)

Add any GitHub repository as a skill registry:

```bash
# Add a GitHub repo as a tap
openskills registry add --github myorg/skills

# Add with custom branch
openskills registry add --github myorg/skills@develop

# Install from specific registry
openskills install myorg/skills:my-skill
```

### Registry Commands

```bash
openskills registry list             # List configured registries
openskills registry status           # Show registry status
openskills registry add --github ... # Add GitHub tap
openskills update                    # Sync all registries
openskills search <query>            # Search for skills
openskills install <skill>           # Install a skill
```

See [Registry Documentation](docs/registry.md) for details on creating and hosting your own registry.

## Documentation

Comprehensive documentation is available in the `docs/` directory:

### Agent Skills Spec Compliance

- [Spec Compliance Overview](docs/agent-skills-spec/README.md) - 100% compatibility status
- [Skill Format Reference](docs/agent-skills-spec/skill-format.md) - SKILL.md with spec annotations
- [Directory Structure](docs/agent-skills-spec/directory-structure.md) - File layout
- [Script Execution](docs/agent-skills-spec/script-execution.md) - SKILL_INPUT and runtime
- [Validation Rules](docs/agent-skills-spec/validation-rules.md) - Field constraints
- [OpenSkills Extensions](docs/agent-skills-spec/openskills-extensions.md) - Features beyond spec
- [API Comparison](docs/agent-skills-spec/api-comparison.md) - Claude API vs OpenSkills

### General Documentation

- [Overview](docs/overview.md) - Architecture and concepts
- [Skill Format](docs/skill-format.md) - SKILL.md structure and fields
- [Script Execution](docs/script-execution.md) - Python and Bash skills
- [WASM Execution](docs/wasm-execution.md) - Sandboxed WebAssembly skills
- [API Reference](docs/api-reference.md) - REST API endpoints
- [Security](docs/security.md) - Security model and best practices
- [Registry Specification](docs/registry.md) - Creating and hosting skill registries

## Roadmap

- **Completed**: 100% Agent Skills spec compatibility
- **Completed**: Full Claude Skills compatibility (Python/Bash script execution)
- **Completed**: WASM-based sandboxed skill execution
- **Completed**: Automatic dependency detection
- **Completed**: Version management with epoch timestamps
- **Completed**: Container persistence for stateful workflows
- **Completed**: GitHub tap system (Homebrew-style registry support)
- **Completed**: Interactive TUI demo with chat and skill execution
- **Future**: Skill marketplace UI
- **Future**: Remote skill execution (distributed runtime)

## License

MIT
