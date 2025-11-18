# WASM Sandbox Runtime Architecture

## Overview

This document describes the next-generation OpenSkills runtime built as a Rust binary with WebAssembly (WASM) sandboxing. The design supports both **local** (embedded web service) and **remote** (deployed service) modes while maintaining full Claude Skills compatibility.

## Motivation

The current Python-based Local Skills Service (Phase 1-2) provides a working foundation but has several limitations:

1. **No sandboxing** – Scripts execute directly on the host machine with full system access
2. **Performance** – Python overhead for each skill invocation
3. **Portability** – Requires Python runtime + dependencies on every deployment
4. **Resource isolation** – No built-in memory/CPU/network limits
5. **Distribution** – Complex deployment story (containers, venvs, etc.)

A Rust binary with WASM sandboxing solves these issues:

- **Security** – Skills run in isolated WASM modules with capability-based permissions
- **Performance** – Near-native execution speed, minimal cold-start overhead
- **Portability** – Single static binary works across Linux/macOS/Windows
- **Resource control** – Fine-grained CPU/memory/fuel limits per skill
- **Distribution** – Download one binary, no runtime dependencies

## Architecture

### Component Overview

```
┌─────────────────────────────────────────────────────────────┐
│                    OpenSkills Rust Binary                   │
│                                                              │
│  ┌────────────────┐         ┌──────────────────────────┐   │
│  │  Web Service   │────────▶│   Skill Registry         │   │
│  │  (Axum/Actix)  │         │   (Metadata catalog)     │   │
│  │                │         └──────────────────────────┘   │
│  │  REST API:     │                     │                   │
│  │  /v1/skills    │         ┌──────────▼──────────────┐   │
│  │  /v1/execute   │         │   WASM Runtime Engine    │   │
│  │  /v1/content   │         │   (Wasmtime/Wasmer)      │   │
│  └────────────────┘         │                          │   │
│                              │  ┌────────────────────┐ │   │
│                              │  │  Skill A (WASM)    │ │   │
│                              │  │  - Input schema    │ │   │
│                              │  │  - Execute fn      │ │   │
│                              │  │  - Output schema   │ │   │
│                              │  └────────────────────┘ │   │
│                              │                          │   │
│                              │  ┌────────────────────┐ │   │
│                              │  │  Skill B (WASM)    │ │   │
│                              │  └────────────────────┘ │   │
│                              └──────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### Rust Binary Structure

```rust
openskills-runtime/
├── src/
│   ├── main.rs                  // CLI entry point
│   ├── server/
│   │   ├── mod.rs               // Web server (Axum)
│   │   ├── routes.rs            // API endpoints
│   │   └── middleware.rs        // Auth, CORS, telemetry
│   ├── runtime/
│   │   ├── mod.rs               // WASM runtime abstraction
│   │   ├── wasmtime.rs          // Wasmtime backend
│   │   ├── wasmer.rs            // Wasmer backend (optional)
│   │   ├── sandbox.rs           // Capability configuration
│   │   └── limits.rs            // Resource limits (fuel, memory)
│   ├── registry/
│   │   ├── mod.rs               // Skill catalog management
│   │   ├── loader.rs            // Load skills from disk/registry
│   │   ├── validator.rs         // Validate skill.json schemas
│   │   └── cache.rs             // LRU cache for compiled WASM
│   ├── skill/
│   │   ├── mod.rs               // Skill definition types
│   │   ├── metadata.rs          // Level 1: name + description
│   │   ├── manifest.rs          // skill.json parser
│   │   └── execution.rs         // Invocation context
│   └── policy/
│       ├── mod.rs               // Policy engine
│       ├── allowlist.rs         // Skill filtering
│       └── audit.rs             // Invocation logging
├── Cargo.toml
└── README.md
```

### WASM Module Interface

Each skill is compiled to a WASM module that exports a canonical interface:

```rust
// skill.wit (WebAssembly Interface Types)
package openskills:skill@1.0.0;

interface skill {
    // Level 1: Metadata (always available)
    metadata: func() -> skill-metadata;

    // Level 2: Instructions (loaded on demand)
    instructions: func() -> string;

    // Level 3: Execute (runs when invoked)
    execute: func(input: string) -> result<string, error-info>;
}

record skill-metadata {
    name: string,
    description: string,
    version: string,
}

record error-info {
    code: string,
    message: string,
}
```

Skills written in any WASM-compatible language (Rust, Python via Pyodide, JavaScript via QuickJS, Go via TinyGo) can compile to this interface.

## Local Mode

### Use Case
Developers running the OpenSkills runtime on their laptop for local development and debugging.

### Deployment Model
```bash
# Download single binary
curl -L https://github.com/openskills/runtime/releases/latest/download/openskills-linux -o openskills
chmod +x openskills

# Run local server
./openskills serve --skills-dir ./my-skills --port 8400

# Server starts on http://127.0.0.1:8400
# - Watches ./my-skills for changes
# - Hot-reloads WASM modules
# - Logs to stdout
```

### Configuration
```toml
# openskills.toml (local mode)
[server]
host = "127.0.0.1"
port = 8400
mode = "local"

[skills]
directory = "./my-skills"
watch = true
reload_on_change = true

[runtime]
engine = "wasmtime"
max_memory_mb = 128
max_fuel = 10_000_000
network_access = "none"

[policy]
allow_all = true  # No filtering in dev mode
audit_log = "./openskills-audit.log"
```

### Local Workflow
1. Developer writes a skill in Rust/Python/JS
2. Compiles to WASM: `openskills build my-skill/`
3. Binary detects new `.wasm` file and hot-reloads
4. Developer tests via OpenSkills SDK wrapper
5. Inspect audit logs for debugging

## Remote Mode

### Use Case
Production deployments where skills run in a centralized, multi-tenant service accessible to multiple applications.

### Deployment Model
```bash
# Deploy as container
docker run -d \
  -p 8400:8400 \
  -v /etc/openskills/config.toml:/config.toml \
  -v /var/lib/openskills/skills:/skills \
  ghcr.io/openskills/runtime:latest \
  serve --config /config.toml

# Or deploy as systemd service
sudo ./openskills install --service
sudo systemctl start openskills
```

### Configuration
```toml
# openskills.toml (remote mode)
[server]
host = "0.0.0.0"
port = 8400
mode = "remote"
tls_cert = "/etc/openskills/cert.pem"
tls_key = "/etc/openskills/key.pem"

[skills]
# Remote mode supports multiple sources
sources = [
    { type = "directory", path = "/var/lib/openskills/skills" },
    { type = "registry", url = "https://registry.openskills.io", auth_token_env = "REGISTRY_TOKEN" },
    { type = "git", repo = "https://github.com/myorg/skills", branch = "main" },
]

[runtime]
engine = "wasmtime"
max_memory_mb = 256
max_fuel = 50_000_000
network_access = "outbound"  # Skills can make HTTP calls

[policy]
# Only allow explicitly listed skills
allow_all = false
allowed_skills = ["repo.search", "pdf-processing", "slack.notify"]
audit_log = "/var/log/openskills/audit.log"

[auth]
# API key authentication for production
require_api_key = true
api_keys_file = "/etc/openskills/api-keys.json"
```

### Remote Workflow
1. Operations team deploys binary via Docker/K8s/systemd
2. Skills are loaded from git repos or skill registry
3. Multiple applications connect via API keys
4. Centralized audit logging and metrics
5. Skill updates roll out via git push or registry publish

## API Contract (Local & Remote)

Both modes expose the **same REST API** for consistency:

### `GET /v1/skills`
List available skills (Level 1 metadata).

**Request:**
```http
GET /v1/skills HTTP/1.1
Authorization: Bearer <api-key>
```

**Response:**
```json
[
  {
    "name": "repo.search",
    "description": "Searches source files using ripgrep",
    "version": "1.0.0",
    "input_schema": { "type": "object", "properties": {"query": {"type": "string"}} },
    "output_schema": { "type": "object", "properties": {"results": {"type": "array"}} }
  }
]
```

### `POST /v1/skills/execute`
Execute a skill in its WASM sandbox.

**Request:**
```json
{
  "skill_name": "repo.search",
  "arguments": {"query": "cache invalidation"},
  "session": {
    "conversation_id": "abc123",
    "user_id": "u-42",
    "trace_id": "a1b2"
  },
  "timeout_ms": 30000,
  "resource_limits": {
    "max_memory_mb": 64,
    "max_fuel": 5000000
  }
}
```

**Response:**
```json
{
  "status": "ok",
  "output": {
    "results": [
      {"path": "src/cache.ts", "line": 218, "snippet": "..."}
    ]
  },
  "metadata": {
    "duration_ms": 523,
    "fuel_consumed": 1234567,
    "memory_used_mb": 12,
    "logs": ["searched 132 files"]
  }
}
```

### `GET /v1/skills/content`
Stream Level 2 instructions or Level 3 resources from a skill.

**Request:**
```http
GET /v1/skills/content?skill=repo.search&path=SKILL.md HTTP/1.1
```

**Response:**
```markdown
---
name: repo.search
description: Searches source files using ripgrep
---

# Repository Search

This skill searches source code repositories efficiently...
```

### `POST /v1/skills/validate`
Validate a skill package before deployment.

**Request:**
```json
{
  "skill_package": "<base64-encoded .wasm or skill.json>"
}
```

**Response:**
```json
{
  "valid": true,
  "errors": [],
  "warnings": ["Input schema missing example field"]
}
```

## Claude Skills Compatibility

### Progressive Disclosure Mapping

Claude Skills use three levels of context:

| Level | Claude API | OpenSkills WASM Runtime |
|-------|-----------|-------------------------|
| **Level 1** | `name` + `description` in system prompt | `metadata()` export in WASM module |
| **Level 2** | `SKILL.md` body loaded on demand | `instructions()` export returns markdown |
| **Level 3** | Scripts/references executed when called | `execute(input)` runs sandboxed WASM |

### Filesystem Semantics

Claude provides a VM with filesystem access. WASM has no filesystem by default, so we emulate it:

**Claude Behavior:**
```bash
# Model reads SKILL.md
Tool: bash
Command: cat pdf-processing/SKILL.md

# Model runs a script
Tool: bash
Command: cd pdf-processing && python scripts/fill_form.py input.pdf
```

**OpenSkills WASM Equivalent:**
```http
# Wrapper calls /v1/skills/content
GET /v1/skills/content?skill=pdf-processing&path=SKILL.md

# Wrapper calls /v1/skills/execute
POST /v1/skills/execute
{
  "skill_name": "pdf-processing",
  "arguments": {"input_file": "input.pdf"}
}
```

The WASM runtime never exposes raw scripts or filesystem paths—it only exposes the **execute interface**.

### Skill Manifest Compatibility

OpenSkills uses `skill.json` that maps to Claude's conventions:

**Claude SKILL.md frontmatter:**
```yaml
---
name: pdf-processing
description: Extract text and fill forms in PDF documents
---
```

**OpenSkills skill.json:**
```json
{
  "version": 1,
  "name": "pdf-processing",
  "description": "Extract text and fill forms in PDF documents",
  "runtime": {
    "type": "wasm",
    "module": "skill.wasm",
    "timeout_ms": 30000,
    "max_memory_mb": 128,
    "network_access": "none"
  },
  "input_schema": { "type": "object", "properties": {"input_file": {"type": "string"}} },
  "output_schema": { "type": "object", "properties": {"text": {"type": "string"}} }
}
```

### Cross-Runtime Compatibility

The same skill package can run in:

1. **Claude API** – Upload SKILL.md + scripts as zip bundle
2. **Claude Code** – Place in `.claude/skills/pdf-processing/`
3. **OpenSkills WASM** – Compile to `skill.wasm` and deploy

**Development workflow:**
```bash
# Author skill in native language (Python, Rust, etc.)
my-skill/
├── SKILL.md              # Claude-compatible frontmatter
├── skill.json            # OpenSkills manifest
├── src/
│   └── main.rs           # Rust implementation
└── build.sh              # Compile to WASM

# Build WASM module
./build.sh  # Outputs skill.wasm

# Test locally with OpenSkills
openskills serve --skills-dir ./my-skill

# Deploy to Claude API (convert WASM to Python wrapper if needed)
openskills convert --to claude-api ./my-skill

# Deploy to OpenSkills remote service
openskills publish --registry https://registry.openskills.io
```

## WASM Runtime Engine

### Why Wasmtime?

We recommend **Wasmtime** as the default WASM runtime:

- **Security** – Sandboxing by default, no access to host system
- **Performance** – Cranelift JIT compiler for near-native speed
- **Standards** – Implements WASI (WebAssembly System Interface)
- **Capabilities** – Fine-grained permissions (filesystem, network, env)
- **Rust-native** – First-class bindings, easy integration
- **Resource limits** – Fuel metering for CPU, memory limits

**Alternative: Wasmer** (also supported)
- Similar security and performance
- Different API surface
- Plugin system for custom runtimes

### Sandbox Configuration

```rust
// runtime/sandbox.rs
use wasmtime::*;

pub struct SkillSandbox {
    engine: Engine,
    linker: Linker<SandboxContext>,
}

pub struct SandboxContext {
    // Capabilities granted to this skill
    capabilities: Capabilities,

    // Resource limits
    fuel: u64,
    max_memory: usize,

    // Input/output
    stdin: Vec<u8>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

pub struct Capabilities {
    // Network access: none, outbound, or full
    network: NetworkAccess,

    // Filesystem access: read-only paths
    filesystem: Vec<PathBuf>,

    // Environment variables allowed
    env_vars: Vec<String>,

    // HTTP client allowed
    http: bool,
}

impl SkillSandbox {
    pub fn new(config: SandboxConfig) -> Result<Self> {
        let mut engine_config = Config::new();
        engine_config.consume_fuel(true); // Enable fuel metering
        engine_config.max_wasm_stack(512 * 1024); // 512 KB stack

        let engine = Engine::new(&engine_config)?;
        let linker = Linker::new(&engine);

        // Only link WASI functions if skill requires them
        if config.capabilities.network != NetworkAccess::None {
            wasmtime_wasi::add_to_linker(&mut linker, |ctx| &mut ctx.wasi)?;
        }

        Ok(Self { engine, linker })
    }

    pub async fn execute(
        &self,
        module_bytes: &[u8],
        input: serde_json::Value,
        limits: ResourceLimits,
    ) -> Result<serde_json::Value> {
        let module = Module::new(&self.engine, module_bytes)?;

        let mut store = Store::new(&self.engine, SandboxContext::new(limits));
        store.add_fuel(limits.max_fuel)?;

        let instance = self.linker.instantiate(&mut store, &module)?;

        // Call the exported "execute" function
        let execute_fn = instance.get_typed_func::<(String,), String>(&mut store, "execute")?;

        let input_json = serde_json::to_string(&input)?;
        let output_json = execute_fn.call(&mut store, (input_json,))?;

        let output: serde_json::Value = serde_json::from_str(&output_json)?;

        Ok(output)
    }
}
```

### Resource Limits

```rust
pub struct ResourceLimits {
    // Maximum fuel (roughly correlates to CPU instructions)
    pub max_fuel: u64,

    // Maximum memory in bytes
    pub max_memory: usize,

    // Wall-clock timeout
    pub timeout_ms: u64,

    // Maximum output size
    pub max_output_bytes: usize,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_fuel: 10_000_000,        // ~10M instructions
            max_memory: 128 * 1024 * 1024, // 128 MB
            timeout_ms: 30_000,            // 30 seconds
            max_output_bytes: 1_024_000,   // 1 MB
        }
    }
}
```

## Skill Authoring for WASM

### Rust Example

```rust
// my-skill/src/lib.rs
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Input {
    query: String,
}

#[derive(Serialize)]
struct Output {
    results: Vec<SearchResult>,
}

#[derive(Serialize)]
struct SearchResult {
    path: String,
    line: u32,
    snippet: String,
}

// Export the canonical interface
#[no_mangle]
pub extern "C" fn execute(input_json: *const u8, input_len: usize) -> *const u8 {
    // Parse input
    let input_bytes = unsafe { std::slice::from_raw_parts(input_json, input_len) };
    let input: Input = serde_json::from_slice(input_bytes).unwrap();

    // Execute skill logic
    let results = search_code(&input.query);

    // Serialize output
    let output = Output { results };
    let output_json = serde_json::to_string(&output).unwrap();

    // Return pointer to output
    output_json.as_ptr()
}

fn search_code(query: &str) -> Vec<SearchResult> {
    // Skill implementation here
    vec![]
}
```

**Build:**
```bash
cargo build --target wasm32-wasi --release
cp target/wasm32-wasi/release/my_skill.wasm skill.wasm
```

### Python Example (via Pyodide)

```python
# my-skill/skill.py
import json

def execute(input_json: str) -> str:
    input_data = json.loads(input_json)
    query = input_data["query"]

    # Skill logic
    results = search_code(query)

    output = {"results": results}
    return json.dumps(output)

def search_code(query: str):
    # Implementation
    return []
```

**Build:**
```bash
# Use pyodide to compile Python to WASM
pyodide build my-skill/
# Outputs skill.wasm
```

### JavaScript Example (via QuickJS)

```javascript
// my-skill/skill.js
function execute(inputJson) {
    const input = JSON.parse(inputJson);
    const results = searchCode(input.query);
    return JSON.stringify({ results });
}

function searchCode(query) {
    // Implementation
    return [];
}

// Export for WASM
globalThis.execute = execute;
```

## Migration Path

### Phase 3 Update: WASM Runtime Foundation

**Original Phase 3:**
- Add hot reload + file watchers to the local service.
- Introduce sandboxed executors (Docker/LXC/Firecracker) and remote execution hooks.
- Provide docker-compose / helm assets for shared deployments.
- Expand pluggable executors (HTTP proxy, workflow trigger, queue-backed jobs).

**Updated Phase 3 (WASM Runtime):**

**3.1 – Core WASM Runtime**
- Build Rust binary with Wasmtime integration
- Implement skill loading, compilation, and execution
- Add resource limits (fuel, memory, timeout)
- Preserve REST API compatibility with Python service

**3.2 – Skill Authoring Tools**
- `openskills build` command to compile skills to WASM
- Support Rust, Python (Pyodide), JavaScript (QuickJS)
- Generate skill.json manifests automatically
- Validate WASM modules against canonical interface

**3.3 – Local Mode**
- Embedded web server (Axum) with hot reload
- File watcher for skill directory changes
- Developer-friendly logging and error messages
- Drop-in replacement for Python service

**3.4 – Remote Mode**
- TLS support for production deployments
- API key authentication
- Multi-source skill loading (directory, git, registry)
- Centralized audit logging

**3.5 – Backward Compatibility**
- Python service continues to work (deprecated but supported)
- Migration guide for existing skills
- Dual-mode deployments (Python + WASM side-by-side)

### Transition Strategy

1. **Phase 3.1-3.3**: Release WASM runtime for local development
2. **Phase 3.4**: Release remote mode for production
3. **Phase 4**: Deprecate Python service, focus on WASM
4. **Phase 5**: Remove Python service, WASM becomes default

### Backward Compatibility

**Existing skills (Python scripts):**
- Option 1: Run in Python-WASM runtime (Pyodide)
- Option 2: Keep Python service running, proxy to WASM for new skills
- Option 3: Rewrite in Rust/JS and compile to WASM

**Existing OpenSkills SDK wrappers:**
- No changes required! REST API remains identical
- Python wrapper works with both services
- Node wrapper works with both services

## Performance Characteristics

### WASM vs Python Service

| Metric | Python Service | WASM Runtime |
|--------|---------------|--------------|
| Cold start | ~50ms | ~5ms |
| Invocation overhead | ~10ms | ~1ms |
| Memory per skill | ~50MB (Python interpreter) | ~5MB (WASM module) |
| CPU efficiency | Interpreted | JIT-compiled (near-native) |
| Isolation | Process boundaries | Memory-safe sandbox |
| Binary size | ~200MB (with deps) | ~15MB (static binary) |

### Expected Throughput

**Local mode (laptop):**
- ~1000 skill invocations/second
- ~100 concurrent skills running

**Remote mode (4-core server):**
- ~10,000 skill invocations/second
- ~1000 concurrent skills running

## Security Model

### Threat Model

**Assumptions:**
- Skills may be written by untrusted third parties
- Skills may attempt to exfiltrate data or consume excessive resources
- The runtime must prevent privilege escalation

**Protections:**

1. **Memory safety** – WASM sandboxing prevents buffer overflows, use-after-free
2. **CPU limits** – Fuel metering prevents infinite loops
3. **Network isolation** – Skills cannot access network unless explicitly granted
4. **Filesystem isolation** – No filesystem access by default
5. **Secrets management** – Environment variables injected securely, never logged

### Capability-Based Security

Skills declare required capabilities in `skill.json`:

```json
{
  "runtime": {
    "capabilities": {
      "network": "outbound",         // Can make HTTP requests
      "filesystem": ["./data"],      // Read-only access to ./data
      "env_vars": ["API_KEY"],       // Can read API_KEY from env
      "max_memory_mb": 256,
      "max_fuel": 50_000_000
    }
  }
}
```

The runtime **enforces these limits** and rejects skills that request excessive permissions.

## Observability

### Metrics (Prometheus)

```
openskills_skill_invocations_total{skill="repo.search", status="ok"}
openskills_skill_duration_seconds{skill="repo.search", p50="0.523"}
openskills_skill_fuel_consumed{skill="repo.search", p99="1234567"}
openskills_skill_memory_used_bytes{skill="repo.search", max="12582912"}
```

### Tracing (OpenTelemetry)

```
span: skill.execute
  - skill_name: repo.search
  - input_size: 42 bytes
  - output_size: 1024 bytes
  - fuel_consumed: 1234567
  - memory_used: 12 MB
  - duration: 523ms
```

### Audit Logs

```json
{
  "timestamp": "2025-01-17T12:34:56Z",
  "event": "skill.executed",
  "skill_name": "repo.search",
  "session": {
    "conversation_id": "abc123",
    "user_id": "u-42",
    "trace_id": "a1b2"
  },
  "input": {"query": "cache invalidation"},
  "output": {"results": [...]},
  "metadata": {
    "duration_ms": 523,
    "fuel_consumed": 1234567,
    "memory_used_mb": 12
  }
}
```

## Skill Packaging and Distribution

### Zip Bundle Format

Skills are packaged as **zip archives** for easy distribution and exchange, compatible with Claude's skill bundle format:

```
my-skill.zip
├── SKILL.md              # Claude-compatible metadata + instructions
├── skill.json            # OpenSkills manifest (WASM-specific)
├── skill.wasm            # Compiled WASM module
├── reference/            # Level 3: Reference docs (optional)
│   ├── api-guide.md
│   └── examples.md
└── assets/               # Templates, schemas, etc. (optional)
    └── schema.json
```

### Publishing Workflow

```bash
# 1. Author skill in Rust/Python/JavaScript
my-skill/
├── SKILL.md
├── skill.json
└── src/
    └── lib.rs

# 2. Build WASM module
openskills build my-skill/
# Outputs: my-skill/skill.wasm

# 3. Package as zip
openskills package my-skill/ -o my-skill.zip
# Creates portable zip bundle

# 4. Publish to registry (optional)
openskills publish my-skill.zip --registry https://registry.openskills.io

# 5. Share directly
# Users can download my-skill.zip and drop into their skills directory
```

### Installation Methods

**Method 1: Local directory**
```bash
unzip my-skill.zip -d ~/.openskills/skills/my-skill
openskills serve --skills-dir ~/.openskills/skills
```

**Method 2: Registry install**
```bash
openskills install my-skill --registry https://registry.openskills.io
# Downloads, verifies signature, and installs automatically
```

**Method 3: Direct URL**
```bash
openskills install https://github.com/myorg/skills/releases/download/v1.0/my-skill.zip
```

**Method 4: Claude.ai upload**
```bash
# Same zip file works in Claude.ai custom skills
# Upload my-skill.zip through web interface
```

### Cross-Platform Compatibility

A single zip bundle can contain:

```
my-skill.zip
├── SKILL.md                    # Claude-compatible
├── skill.json                  # OpenSkills manifest
├── skill.wasm                  # WASM module (runs anywhere)
├── scripts/                    # Fallback for Claude API/Code
│   └── execute.py              # Python implementation
└── reference/
    └── api-guide.md
```

**Runtime selection:**
- **OpenSkills WASM runtime**: Uses `skill.wasm`
- **Claude API/Code**: Uses `scripts/execute.py`
- **Claude.ai**: Uses `scripts/execute.py` (no WASM support yet)

This allows the **same zip file** to work across all Claude surfaces and OpenSkills.

### Skill Registry

Future work includes a public skill registry similar to npm/PyPI:

```bash
# Search for skills
openskills search "pdf processing"

# View skill info
openskills info pdf-processing

# Install specific version
openskills install pdf-processing@1.2.0

# Update all skills
openskills update
```

**Registry features:**
- Semantic versioning
- Cryptographic signatures for verification
- Dependency resolution (skills can depend on other skills)
- Usage analytics (download counts, ratings)
- Security scanning (automated WASM validation)

## Runtime Limitations

While the WASM sandbox runtime provides significant benefits, there are important limitations to understand:

### 1. WASM Execution Constraints

**No Direct System Calls**
- WASM modules cannot make direct system calls (by design)
- Must use WASI (WebAssembly System Interface) for I/O
- Host environment controls all capabilities

**Impact:**
- Skills cannot spawn arbitrary processes
- Cannot access raw file descriptors or sockets
- No direct access to system APIs (registry, D-Bus, etc.)

**Workaround:**
- Use WASI-approved APIs for filesystem/network
- Request capabilities via `skill.json` manifest
- For advanced system integration, use host functions (see Host Function Extensions)

---

### 2. Language Support Limitations

**Tier 1: Full Support**
- **Rust** - Native WASM target, excellent tooling, smallest binaries
- **AssemblyScript** - TypeScript-like language designed for WASM

**Tier 2: Good Support (via compilers)**
- **Python** - Via Pyodide (~3MB runtime overhead)
- **JavaScript** - Via QuickJS or SpiderMonkey (~1MB overhead)
- **Go** - Via TinyGo (limited std library)
- **C/C++** - Via Emscripten or clang

**Tier 3: Limited/Experimental**
- **Ruby** - Via ruby.wasm (experimental)
- **Java** - Via TeaVM or CheerpJ (large binaries)
- **.NET/C#** - Via Blazor WASM (large binaries)

**Not Supported:**
- Languages without WASM compilers (e.g., legacy PHP, Perl)

**Impact:**
- Existing Python skills require Pyodide (adds ~3MB to bundle)
- Dynamic languages have larger binary sizes
- Some standard library features unavailable (threading, async I/O)

**Workaround:**
- Rewrite critical skills in Rust for best performance
- Accept larger bundle sizes for Python/JS skills
- Use async WASI APIs for I/O operations

---

### 3. Performance Considerations

**Startup Overhead**
- **WASM compilation**: ~5-50ms depending on module size
- **Pyodide startup**: ~100-200ms (loads Python interpreter)
- **First invocation**: May require JIT warm-up

**Memory Limits**
- WASM linear memory is contiguous (cannot allocate scattered pages)
- Maximum memory per module: 4GB (32-bit addressing)
- Frequent allocations can cause fragmentation

**Impact:**
- Skills using large datasets may hit memory limits
- Cold starts for Python/JS skills slower than Rust
- Skills cannot use multi-GB memory efficiently

**Workaround:**
- Use streaming APIs for large datasets
- Cache compiled WASM modules to avoid recompilation
- Set realistic `max_memory_mb` limits per skill
- For very large tasks, use HTTP proxy execution mode

---

### 4. I/O and System Access Limitations

**No Filesystem by Default**
- WASM has no filesystem access unless explicitly granted
- WASI provides virtual filesystem (mapped from host)

**No Network by Default**
- WASM cannot open sockets directly
- Must use WASI sockets API or host HTTP client

**No Environment Variables**
- WASM cannot read `$HOME`, `$PATH`, etc.
- Environment must be injected by host

**Impact:**
- Skills cannot:
  - Read arbitrary files from host system
  - Make HTTP requests without permission
  - Access environment variables or secrets
  - Spawn child processes

**Workaround:**
- Declare required capabilities in `skill.json`:
  ```json
  {
    "runtime": {
      "capabilities": {
        "filesystem": ["/tmp/skill-data"],     // Read-only mount
        "network": "outbound",                  // Allow HTTP
        "env_vars": ["API_KEY", "DATABASE_URL"] // Inject secrets
      }
    }
  }
  ```
- Use host functions for privileged operations (see below)

---

### 5. No Shared State Between Invocations

**Stateless by Design**
- Each skill execution starts fresh (no global state)
- Cannot maintain connection pools, caches, or sessions
- No shared memory between invocations

**Impact:**
- Database connection must be re-established each time
- Cannot implement rate limiting or circuit breakers in-module
- Skills cannot "remember" previous invocations

**Workaround:**
- Use session context (`conversation_id`) to track state externally
- Implement connection pooling in the **host runtime** (not in WASM)
- Store state in external services (Redis, database)
- Use workflow skills for multi-step stateful tasks

---

### 6. Debugging and Observability Challenges

**Limited Debugging Tools**
- WASM stack traces can be cryptic (function indices instead of names)
- No interactive debugger for WASM modules (yet)
- Print debugging requires stdout capture

**No Profiling**
- Cannot use native profilers (perf, Instruments)
- WASM profiling tools are immature

**Impact:**
- Harder to debug issues in production
- Performance optimization requires trial-and-error

**Workaround:**
- Compile with debug symbols (`-g` flag)
- Use structured logging with `log` level
- Emit custom metrics via host functions
- Test skills extensively in local mode before deploying

---

### 7. Binary Size Constraints

**WASM Module Sizes**
- Rust skill: ~100KB - 1MB (optimized)
- Python skill (Pyodide): ~3-5MB
- JavaScript skill (QuickJS): ~1-2MB
- Skill with heavy dependencies: 5-20MB

**Impact:**
- Large modules slow down cold starts
- Network transfer time for remote mode
- Storage costs for skill registries

**Workaround:**
- Use `wasm-opt` to optimize binaries (30-50% reduction)
- Enable brotli compression for distribution (~50% reduction)
- Lazy-load heavy dependencies only when needed
- Share common dependencies across skills (future work)

---

### 8. Security Trade-offs

**Overly Restrictive?**
- Default sandboxing may be too strict for some use cases
- Skills that need broad filesystem access won't work

**Capability Creep Risk**
- Skills may request excessive permissions "just in case"
- Users may approve dangerous capabilities without understanding risks

**Impact:**
- Some legitimate use cases require relaxing sandbox
- Trust model depends on skill publisher reputation

**Workaround:**
- Tier capabilities: "network-read" vs "network-write" vs "network-admin"
- Skill registry shows permission requests clearly
- Runtime warns users when installing high-privilege skills
- Code signing ensures skills haven't been tampered with

---

### 9. Compatibility with Existing Skills

**Migration Burden**
- Existing Python skills must be rewritten or adapted for Pyodide
- Scripts using system commands (`subprocess`, `os.system`) won't work

**API Differences**
- WASI filesystem API differs from POSIX
- Network APIs differ from BSD sockets

**Impact:**
- Phase 1-2 skills require migration effort
- Not all skills can be ported (e.g., those requiring root)

**Workaround:**
- Provide migration guide and tooling (`openskills migrate`)
- Support dual-mode: Python service for legacy, WASM for new skills
- Offer automated conversion for simple skills

---

### 10. Platform-Specific Limitations

**Architecture Support**
- WASM works on x86_64, ARM64, RISC-V
- Older architectures (32-bit ARM, MIPS) may have limited support

**Operating System Quirks**
- Windows: WASI path handling differences
- macOS: Code signing requirements for binaries
- Linux: Container runtimes may block WASM execution

**Impact:**
- Skills may behave differently across platforms
- Binary distribution requires testing on all targets

**Workaround:**
- Test on all major platforms (Linux, macOS, Windows)
- Use GitHub Actions for cross-platform CI
- Publish platform-specific binary releases

---

## Working Around Limitations: Host Function Extensions

For skills that need capabilities beyond WASM's sandbox, we provide **host functions** - native Rust functions callable from WASM:

```rust
// Host function example: Make HTTP request
#[wasmtime::component::bindgen!]
mod bindings {
    export interface {
        // Callable from WASM
        http-get: func(url: string) -> result<string, string>;
    }
}

// Implemented in host runtime (Rust)
impl bindings::Guest for HostContext {
    fn http_get(&mut self, url: String) -> Result<String, String> {
        // Host performs HTTP request on behalf of skill
        let response = reqwest::blocking::get(&url)
            .map_err(|e| e.to_string())?
            .text()
            .map_err(|e| e.to_string())?;
        Ok(response)
    }
}
```

**Host Functions Catalog:**

See the comprehensive Host Functions API Reference below for detailed specifications of all available capabilities.

**Example: Skill using host HTTP function**

```rust
// skill.rs
wit_bindgen::generate!({
    world: "openskills-skill",
    exports: {
        "execute": Execute,
    },
    imports: {
        "http": "openskills:http@1.0.0",
    }
});

struct Execute;

impl Guest for Execute {
    fn execute(input: String) -> Result<String, String> {
        // Call host HTTP function
        let html = http::get("https://example.com")?;

        // Process HTML
        let result = parse_html(&html);

        Ok(serde_json::to_string(&result).unwrap())
    }
}
```

This approach balances **security** (host enforces policies) with **flexibility** (skills can do useful work).

---

## Host Functions API Reference

The OpenSkills WASM runtime provides a comprehensive set of host functions that give skills scripting power while maintaining security through capability-based access control. All host functions are implemented in the Rust runtime and exposed to WASM modules via WebAssembly Interface Types (WIT).

### Function Categories

- [HTTP & Network](#http--network)
- [Data Formats & Parsing](#data-formats--parsing)
- [Text Processing](#text-processing)
- [Mathematics & Computation](#mathematics--computation)
- [Cryptography & Hashing](#cryptography--hashing)
- [Filesystem Operations](#filesystem-operations)
- [Key-Value Storage](#key-value-storage)
- [Time & Date](#time--date)
- [Random & UUID Generation](#random--uuid-generation)
- [Environment & Secrets](#environment--secrets)
- [Logging & Observability](#logging--observability)
- [Process Control](#process-control)

---

### HTTP & Network

#### `http.request`
Make HTTP/HTTPS requests with full control over method, headers, and body.

```rust
fn request(config: HttpRequest) -> Result<HttpResponse, HttpError>

struct HttpRequest {
    method: String,        // GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS
    url: String,           // Full URL including query params
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    timeout_ms: Option<u32>,
    follow_redirects: bool,
}

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}
```

**Capability:** `network: outbound`

**Example:**
```rust
let response = http::request(HttpRequest {
    method: "POST".to_string(),
    url: "https://api.example.com/data".to_string(),
    headers: vec![
        ("Content-Type".to_string(), "application/json".to_string()),
        ("Authorization".to_string(), "Bearer token123".to_string()),
    ],
    body: Some(br#"{"query": "test"}"#.to_vec()),
    timeout_ms: Some(30000),
    follow_redirects: true,
})?;

if response.status == 200 {
    let body_text = String::from_utf8(response.body)?;
    // Process response
}
```

---

#### `http.get`
Convenience method for GET requests.

```rust
fn get(url: String) -> Result<Vec<u8>, HttpError>
```

**Capability:** `network: outbound`

**Example:**
```rust
let html = http::get("https://example.com")?;
let text = String::from_utf8(html)?;
```

---

#### `http.post`
Convenience method for POST requests.

```rust
fn post(url: String, body: Vec<u8>, content_type: String) -> Result<Vec<u8>, HttpError>
```

**Capability:** `network: outbound`

**Example:**
```rust
let response = http::post(
    "https://api.example.com/submit".to_string(),
    json_data.as_bytes().to_vec(),
    "application/json".to_string()
)?;
```

---

#### `http.download`
Download large files with streaming support.

```rust
fn download(url: String, max_size_mb: u32) -> Result<Vec<u8>, HttpError>
```

**Capability:** `network: outbound`

**Example:**
```rust
// Download with 10MB limit
let pdf_data = http::download("https://example.com/report.pdf".to_string(), 10)?;
```

---

### Data Formats & Parsing

#### `json.parse`
Parse JSON string into structured value.

```rust
fn parse(json_str: String) -> Result<JsonValue, ParseError>

enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}
```

**Capability:** Always allowed

**Example:**
```rust
let value = json::parse(r#"{"name": "Alice", "age": 30}"#)?;
match value {
    JsonValue::Object(fields) => {
        // Access fields
    }
    _ => return Err("Expected object"),
}
```

---

#### `json.stringify`
Convert structured value to JSON string.

```rust
fn stringify(value: JsonValue, pretty: bool) -> Result<String, SerializeError>
```

**Capability:** Always allowed

**Example:**
```rust
let obj = JsonValue::Object(vec![
    ("name".to_string(), JsonValue::String("Alice".to_string())),
    ("age".to_string(), JsonValue::Number(30.0)),
]);
let json_str = json::stringify(obj, true)?;
```

---

#### `json.query`
Query JSON using JSONPath syntax.

```rust
fn query(json_str: String, path: String) -> Result<Vec<JsonValue>, QueryError>
```

**Capability:** Always allowed

**Example:**
```rust
let users = json::query(data, "$.users[*].name")?;
// Returns array of all user names
```

---

#### `xml.parse`
Parse XML string into structured document.

```rust
fn parse(xml_str: String) -> Result<XmlNode, ParseError>

struct XmlNode {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<XmlNode>,
    text: Option<String>,
}
```

**Capability:** Always allowed

**Example:**
```rust
let doc = xml::parse(r#"<root><item id="1">Test</item></root>"#)?;
```

---

#### `xml.query`
Query XML using XPath syntax.

```rust
fn query(xml_str: String, xpath: String) -> Result<Vec<XmlNode>, QueryError>
```

**Capability:** Always allowed

**Example:**
```rust
let items = xml::query(xml_data, "//item[@active='true']")?;
```

---

#### `yaml.parse`
Parse YAML string into JSON-compatible value.

```rust
fn parse(yaml_str: String) -> Result<JsonValue, ParseError>
```

**Capability:** Always allowed

**Example:**
```rust
let config = yaml::parse(r#"
app:
  name: MyApp
  version: 1.0
"#)?;
```

---

#### `yaml.stringify`
Convert value to YAML string.

```rust
fn stringify(value: JsonValue) -> Result<String, SerializeError>
```

**Capability:** Always allowed

---

#### `csv.parse`
Parse CSV string into rows and columns.

```rust
fn parse(csv_str: String, has_header: bool) -> Result<CsvData, ParseError>

struct CsvData {
    headers: Option<Vec<String>>,
    rows: Vec<Vec<String>>,
}
```

**Capability:** Always allowed

**Example:**
```rust
let data = csv::parse("name,age\nAlice,30\nBob,25", true)?;
for row in data.rows {
    println!("{:?}", row);
}
```

---

#### `csv.stringify`
Convert structured data to CSV string.

```rust
fn stringify(data: CsvData) -> Result<String, SerializeError>
```

**Capability:** Always allowed

---

#### `toml.parse`
Parse TOML configuration format.

```rust
fn parse(toml_str: String) -> Result<JsonValue, ParseError>
```

**Capability:** Always allowed

---

#### `base64.encode`
Encode bytes to base64 string.

```rust
fn encode(data: Vec<u8>) -> String
```

**Capability:** Always allowed

**Example:**
```rust
let encoded = base64::encode(b"Hello, World!".to_vec());
// Returns: "SGVsbG8sIFdvcmxkIQ=="
```

---

#### `base64.decode`
Decode base64 string to bytes.

```rust
fn decode(encoded: String) -> Result<Vec<u8>, DecodeError>
```

**Capability:** Always allowed

---

#### `url.parse`
Parse URL into components.

```rust
fn parse(url_str: String) -> Result<Url, ParseError>

struct Url {
    scheme: String,
    host: String,
    port: Option<u16>,
    path: String,
    query: Vec<(String, String)>,
    fragment: Option<String>,
}
```

**Capability:** Always allowed

**Example:**
```rust
let url = url::parse("https://example.com:8080/path?key=value#section")?;
assert_eq!(url.scheme, "https");
assert_eq!(url.host, "example.com");
assert_eq!(url.port, Some(8080));
```

---

#### `url.build`
Build URL from components.

```rust
fn build(url: Url) -> String
```

**Capability:** Always allowed

---

### Text Processing

#### `text.regex_match`
Test if text matches regular expression.

```rust
fn regex_match(pattern: String, text: String) -> Result<bool, RegexError>
```

**Capability:** Always allowed

**Example:**
```rust
let is_email = text::regex_match(r"^[^@]+@[^@]+\.[^@]+$", email_addr)?;
```

---

#### `text.regex_find`
Find all matches of regular expression.

```rust
fn regex_find(pattern: String, text: String) -> Result<Vec<RegexMatch>, RegexError>

struct RegexMatch {
    text: String,
    start: usize,
    end: usize,
    groups: Vec<String>,
}
```

**Capability:** Always allowed

**Example:**
```rust
let matches = text::regex_find(r"\b\w+@\w+\.\w+\b", document)?;
for m in matches {
    println!("Found email: {}", m.text);
}
```

---

#### `text.regex_replace`
Replace matches with substitution.

```rust
fn regex_replace(pattern: String, text: String, replacement: String) -> Result<String, RegexError>
```

**Capability:** Always allowed

**Example:**
```rust
let clean = text::regex_replace(r"<[^>]+>", html, "")?; // Strip HTML tags
```

---

#### `text.split`
Split string by delimiter or pattern.

```rust
fn split(text: String, delimiter: String, max_splits: Option<usize>) -> Vec<String>
```

**Capability:** Always allowed

---

#### `text.trim`
Remove whitespace from start and end.

```rust
fn trim(text: String) -> String
```

**Capability:** Always allowed

---

#### `text.template`
Simple template substitution with variables.

```rust
fn template(template: String, variables: Vec<(String, String)>) -> String
```

**Capability:** Always allowed

**Example:**
```rust
let result = text::template(
    "Hello {{name}}, you have {{count}} messages",
    vec![
        ("name".to_string(), "Alice".to_string()),
        ("count".to_string(), "5".to_string()),
    ]
);
// Returns: "Hello Alice, you have 5 messages"
```

---

#### `text.normalize`
Unicode normalization (NFC, NFD, NFKC, NFKD).

```rust
fn normalize(text: String, form: String) -> String
```

**Capability:** Always allowed

---

#### `text.slugify`
Convert text to URL-safe slug.

```rust
fn slugify(text: String) -> String
```

**Capability:** Always allowed

**Example:**
```rust
let slug = text::slugify("Hello World! 123");
// Returns: "hello-world-123"
```

---

### Mathematics & Computation

#### `math.eval`
Evaluate mathematical expressions safely.

```rust
fn eval(expression: String) -> Result<f64, MathError>
```

**Capability:** Always allowed

**Example:**
```rust
let result = math::eval("2 + 3 * 4")?;  // Returns: 14.0
let sqrt_val = math::eval("sqrt(16)")?;  // Returns: 4.0
```

**Supported operators:** `+`, `-`, `*`, `/`, `^` (power), `%` (modulo)

**Supported functions:** `sqrt`, `sin`, `cos`, `tan`, `log`, `ln`, `abs`, `ceil`, `floor`, `round`, `min`, `max`

---

#### `math.stats`
Calculate statistical measures from dataset.

```rust
fn stats(data: Vec<f64>) -> Stats

struct Stats {
    count: usize,
    sum: f64,
    mean: f64,
    median: f64,
    mode: f64,
    std_dev: f64,
    variance: f64,
    min: f64,
    max: f64,
    percentile_25: f64,
    percentile_75: f64,
}
```

**Capability:** Always allowed

**Example:**
```rust
let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
let s = math::stats(values);
println!("Mean: {}, StdDev: {}", s.mean, s.std_dev);
```

---

#### `math.matrix_multiply`
Matrix multiplication for linear algebra.

```rust
fn matrix_multiply(a: Matrix, b: Matrix) -> Result<Matrix, MathError>

struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<f64>,
}
```

**Capability:** Always allowed

---

#### `math.vector_dot`
Dot product of two vectors.

```rust
fn vector_dot(a: Vec<f64>, b: Vec<f64>) -> Result<f64, MathError>
```

**Capability:** Always allowed

---

#### `math.cosine_similarity`
Calculate cosine similarity between vectors.

```rust
fn cosine_similarity(a: Vec<f64>, b: Vec<f64>) -> Result<f64, MathError>
```

**Capability:** Always allowed

**Example:**
```rust
// Useful for text similarity, embeddings, etc.
let sim = math::cosine_similarity(embedding1, embedding2)?;
```

---

#### `math.percentile`
Calculate percentile from dataset.

```rust
fn percentile(data: Vec<f64>, p: f64) -> Result<f64, MathError>
```

**Capability:** Always allowed

---

### Cryptography & Hashing

#### `crypto.hash`
Compute cryptographic hash.

```rust
fn hash(algorithm: String, data: Vec<u8>) -> Result<Vec<u8>, CryptoError>
```

**Supported algorithms:** `sha256`, `sha512`, `sha1` (legacy), `md5` (legacy), `blake3`

**Capability:** Always allowed

**Example:**
```rust
let hash = crypto::hash("sha256", b"Hello, World!".to_vec())?;
let hex = hex::encode(hash);
```

---

#### `crypto.hmac`
Compute HMAC signature.

```rust
fn hmac(algorithm: String, key: Vec<u8>, data: Vec<u8>) -> Result<Vec<u8>, CryptoError>
```

**Capability:** `secrets: true` (if key is from vault)

**Example:**
```rust
let signature = crypto::hmac("sha256", secret_key, message)?;
```

---

#### `crypto.random_bytes`
Generate cryptographically secure random bytes.

```rust
fn random_bytes(length: usize) -> Vec<u8>
```

**Capability:** Always allowed

---

#### `crypto.aes_encrypt`
Encrypt data with AES-256-GCM.

```rust
fn aes_encrypt(key: Vec<u8>, plaintext: Vec<u8>) -> Result<EncryptedData, CryptoError>

struct EncryptedData {
    ciphertext: Vec<u8>,
    nonce: Vec<u8>,
    tag: Vec<u8>,
}
```

**Capability:** `crypto: true`

---

#### `crypto.aes_decrypt`
Decrypt data with AES-256-GCM.

```rust
fn aes_decrypt(key: Vec<u8>, encrypted: EncryptedData) -> Result<Vec<u8>, CryptoError>
```

**Capability:** `crypto: true`

---

#### `crypto.verify_signature`
Verify digital signature (RSA, Ed25519).

```rust
fn verify_signature(algorithm: String, public_key: Vec<u8>, message: Vec<u8>, signature: Vec<u8>) -> Result<bool, CryptoError>
```

**Capability:** Always allowed

---

### Filesystem Operations

#### `fs.read_file`
Read file from allowed paths.

```rust
fn read_file(path: String) -> Result<Vec<u8>, FsError>
```

**Capability:** `filesystem: [allowed_paths]`

**Example:**
```rust
let content = fs::read_file("/tmp/skill-data/input.txt")?;
let text = String::from_utf8(content)?;
```

---

#### `fs.write_file`
Write file to allowed paths.

```rust
fn write_file(path: String, data: Vec<u8>) -> Result<(), FsError>
```

**Capability:** `filesystem: [allowed_paths]`

---

#### `fs.list_dir`
List directory contents.

```rust
fn list_dir(path: String) -> Result<Vec<DirEntry>, FsError>

struct DirEntry {
    name: String,
    is_dir: bool,
    size: u64,
    modified_ms: u64,
}
```

**Capability:** `filesystem: [allowed_paths]`

---

#### `fs.exists`
Check if path exists.

```rust
fn exists(path: String) -> Result<bool, FsError>
```

**Capability:** `filesystem: [allowed_paths]`

---

#### `fs.mkdir`
Create directory.

```rust
fn mkdir(path: String, recursive: bool) -> Result<(), FsError>
```

**Capability:** `filesystem: [allowed_paths]`

---

#### `fs.remove`
Delete file or directory.

```rust
fn remove(path: String, recursive: bool) -> Result<(), FsError>
```

**Capability:** `filesystem: [allowed_paths]`

---

### Key-Value Storage

#### `kv.get`
Retrieve value from key-value store.

```rust
fn get(key: String) -> Result<Option<Vec<u8>>, KvError>
```

**Capability:** `kv_store: true`

**Example:**
```rust
if let Some(cached) = kv::get("cache:result:123")? {
    let value: CachedResult = serde_json::from_slice(&cached)?;
    return Ok(value);
}
```

---

#### `kv.set`
Store value with optional TTL.

```rust
fn set(key: String, value: Vec<u8>, ttl_seconds: Option<u64>) -> Result<(), KvError>
```

**Capability:** `kv_store: true`

**Example:**
```rust
// Cache for 1 hour
kv::set("cache:result:123", data, Some(3600))?;
```

---

#### `kv.delete`
Delete key from store.

```rust
fn delete(key: String) -> Result<bool, KvError>
```

**Capability:** `kv_store: true`

---

#### `kv.exists`
Check if key exists.

```rust
fn exists(key: String) -> Result<bool, KvError>
```

**Capability:** `kv_store: true`

---

#### `kv.list_keys`
List keys matching pattern.

```rust
fn list_keys(pattern: String) -> Result<Vec<String>, KvError>
```

**Capability:** `kv_store: true`

**Example:**
```rust
let cache_keys = kv::list_keys("cache:*")?;
```

---

### Time & Date

#### `time.now`
Get current Unix timestamp.

```rust
fn now() -> u64  // Milliseconds since epoch
```

**Capability:** Always allowed

---

#### `time.format`
Format timestamp as string.

```rust
fn format(timestamp_ms: u64, format: String, timezone: String) -> Result<String, TimeError>
```

**Capability:** Always allowed

**Example:**
```rust
let formatted = time::format(
    time::now(),
    "%Y-%m-%d %H:%M:%S",
    "America/New_York"
)?;
// Returns: "2025-01-17 14:30:00"
```

---

#### `time.parse`
Parse date/time string.

```rust
fn parse(datetime_str: String, format: String) -> Result<u64, TimeError>
```

**Capability:** Always allowed

---

#### `time.add`
Add duration to timestamp.

```rust
fn add(timestamp_ms: u64, duration: Duration) -> u64

struct Duration {
    days: i32,
    hours: i32,
    minutes: i32,
    seconds: i32,
}
```

**Capability:** Always allowed

---

#### `time.diff`
Calculate difference between timestamps.

```rust
fn diff(start_ms: u64, end_ms: u64) -> Duration
```

**Capability:** Always allowed

---

### Random & UUID Generation

#### `random.int`
Generate random integer in range.

```rust
fn int(min: i64, max: i64) -> i64
```

**Capability:** Always allowed

---

#### `random.float`
Generate random float in range.

```rust
fn float(min: f64, max: f64) -> f64
```

**Capability:** Always allowed

---

#### `random.choice`
Choose random element from array.

```rust
fn choice(items: Vec<String>) -> String
```

**Capability:** Always allowed

---

#### `random.shuffle`
Shuffle array randomly.

```rust
fn shuffle(items: Vec<String>) -> Vec<String>
```

**Capability:** Always allowed

---

#### `uuid.v4`
Generate UUID v4.

```rust
fn v4() -> String
```

**Capability:** Always allowed

**Example:**
```rust
let id = uuid::v4();
// Returns: "550e8400-e29b-41d4-a716-446655440000"
```

---

#### `uuid.v7`
Generate UUID v7 (time-ordered).

```rust
fn v7() -> String
```

**Capability:** Always allowed

---

### Environment & Secrets

#### `env.get`
Get environment variable (must be declared in manifest).

```rust
fn get(name: String) -> Result<String, EnvError>
```

**Capability:** `env_vars: [allowed_names]`

**Example:**
```rust
let api_key = env::get("API_KEY")?;
```

---

#### `secret.get`
Retrieve secret from vault (HashiCorp Vault, AWS Secrets Manager, etc.).

```rust
fn get(name: String) -> Result<String, SecretError>
```

**Capability:** `secrets: [allowed_names]`

**Example:**
```rust
let db_password = secret::get("database/prod/password")?;
```

---

### Logging & Observability

#### `log.debug` / `log.info` / `log.warn` / `log.error`
Emit structured logs.

```rust
fn debug(message: String, fields: Vec<(String, String)>) -> ()
fn info(message: String, fields: Vec<(String, String)>) -> ()
fn warn(message: String, fields: Vec<(String, String)>) -> ()
fn error(message: String, fields: Vec<(String, String)>) -> ()
```

**Capability:** Always allowed

**Example:**
```rust
log::info("Processing request", vec![
    ("user_id".to_string(), user_id.to_string()),
    ("duration_ms".to_string(), duration.to_string()),
]);
```

---

#### `metric.counter`
Increment counter metric.

```rust
fn counter(name: String, value: i64, tags: Vec<(String, String)>) -> ()
```

**Capability:** Always allowed

**Example:**
```rust
metric::counter("skill.invocations", 1, vec![
    ("skill".to_string(), "pdf-processing".to_string()),
    ("status".to_string(), "success".to_string()),
]);
```

---

#### `metric.gauge`
Set gauge metric.

```rust
fn gauge(name: String, value: f64, tags: Vec<(String, String)>) -> ()
```

**Capability:** Always allowed

---

#### `metric.histogram`
Record histogram value.

```rust
fn histogram(name: String, value: f64, tags: Vec<(String, String)>) -> ()
```

**Capability:** Always allowed

**Example:**
```rust
metric::histogram("skill.duration_ms", duration_ms, vec![
    ("skill".to_string(), "pdf-processing".to_string()),
]);
```

---

#### `trace.span_start`
Start distributed tracing span.

```rust
fn span_start(name: String, parent_id: Option<String>) -> String  // Returns span_id
```

**Capability:** Always allowed

---

#### `trace.span_end`
End distributed tracing span.

```rust
fn span_end(span_id: String, fields: Vec<(String, String)>) -> ()
```

**Capability:** Always allowed

---

### Process Control

#### `process.sleep`
Sleep for specified duration (non-blocking at host level).

```rust
fn sleep(duration_ms: u32) -> ()
```

**Capability:** Always allowed

**Example:**
```rust
process::sleep(1000);  // Sleep for 1 second
```

---

#### `process.abort`
Abort skill execution with error message.

```rust
fn abort(message: String) -> !
```

**Capability:** Always allowed

---

#### `process.timeout_remaining`
Get remaining time before skill times out.

```rust
fn timeout_remaining() -> u32  // Milliseconds remaining
```

**Capability:** Always allowed

**Example:**
```rust
let remaining = process::timeout_remaining();
if remaining < 5000 {
    // Less than 5 seconds left, wrap up quickly
}
```

---

#### `process.fuel_remaining`
Get remaining fuel (CPU budget).

```rust
fn fuel_remaining() -> u64
```

**Capability:** Always allowed

---

## Complete Example: Web Scraper Skill

Here's a realistic example showing multiple host functions working together:

```rust
// web-scraper skill implementation
use openskills_sdk::*;

#[derive(Deserialize)]
struct Input {
    url: String,
    css_selector: String,
}

#[derive(Serialize)]
struct Output {
    results: Vec<ScrapedItem>,
    cached: bool,
}

#[derive(Serialize)]
struct ScrapedItem {
    text: String,
    href: Option<String>,
}

fn execute(input: Input) -> Result<Output, Error> {
    // 1. Check cache first
    let cache_key = format!("scrape:{}", crypto::hash("sha256", input.url.as_bytes()));

    if let Some(cached_data) = kv::get(&cache_key)? {
        log::info("Cache hit", vec![("url", &input.url)]);
        let results = json::parse(String::from_utf8(cached_data)?)?;
        return Ok(Output { results, cached: true });
    }

    // 2. Fetch HTML
    log::info("Fetching URL", vec![("url", &input.url)]);
    let html_bytes = http::get(&input.url)?;
    let html = String::from_utf8(html_bytes)?;

    // 3. Parse and extract data
    let results = extract_items(&html, &input.css_selector)?;

    // 4. Cache results for 1 hour
    let results_json = json::stringify(&results, false)?;
    kv::set(&cache_key, results_json.as_bytes(), Some(3600))?;

    // 5. Record metrics
    metric::counter("scraper.requests", 1, vec![
        ("cached", "false"),
    ]);

    Ok(Output { results, cached: false })
}

fn extract_items(html: &str, selector: &str) -> Result<Vec<ScrapedItem>, Error> {
    // Use regex to find matching elements (simplified)
    let pattern = format!(r#"<[^>]*class="[^"]*{}[^"]*"[^>]*>(.*?)</[^>]+>"#, selector);
    let matches = text::regex_find(&pattern, html)?;

    let mut items = Vec::new();
    for m in matches {
        // Extract href if present
        let href_pattern = r#"href="([^"]+)""#;
        let href = text::regex_find(href_pattern, &m.text)?
            .first()
            .and_then(|m| m.groups.get(0).cloned());

        items.push(ScrapedItem {
            text: text::trim(m.groups[0].clone()),
            href,
        });
    }

    Ok(items)
}
```

This skill demonstrates:
- ✅ HTTP requests (`http::get`)
- ✅ Cryptographic hashing (`crypto::hash`)
- ✅ Key-value caching (`kv::get`, `kv::set`)
- ✅ Text parsing (`text::regex_find`, `text::trim`)
- ✅ JSON handling (`json::parse`, `json::stringify`)
- ✅ Logging (`log::info`)
- ✅ Metrics (`metric::counter`)

All while running in a secure WASM sandbox!

---

## Summary of Limitations

| Category | Limitation | Severity | Workaround |
|----------|-----------|----------|------------|
| System calls | No direct access | Medium | Use WASI APIs + host functions |
| Languages | Limited to WASM targets | Medium | Pyodide/QuickJS for Python/JS |
| Performance | Pyodide cold start ~200ms | Low | Cache compiled modules |
| Memory | 4GB per module limit | Low | Stream large datasets |
| I/O | No filesystem/network by default | High | Declare capabilities in manifest |
| State | Stateless execution | Medium | External state storage |
| Debugging | Poor stack traces | Medium | Compile with debug symbols |
| Binary size | Python skills ~5MB | Low | Use wasm-opt + compression |
| Security | Sandbox may be too strict | Medium | Host functions for privileged ops |
| Migration | Existing skills need porting | High | Dual-mode runtime + migration tools |

**Overall Assessment:**

The WASM runtime is ideal for:
- ✅ Data processing and transformation skills
- ✅ API integration skills (with `network: outbound`)
- ✅ Text parsing, analysis, summarization
- ✅ Code generation and linting
- ✅ Skills written in Rust (best performance)

Less suitable for:
- ❌ Skills requiring broad filesystem access
- ❌ Skills that spawn complex subprocesses
- ❌ Skills needing root privileges
- ❌ Skills with very large memory requirements (>4GB)
- ❌ Real-time low-latency requirements (<1ms)

For these edge cases, the **HTTP proxy executor** or **container executor** (Phase 3) may be better suited.

## Mobile Device Support

### Overview

Yes, the OpenSkills WASM runtime can be compiled to run on mobile devices (iOS and Android). The Rust binary and WASM sandbox are portable across platforms, making it possible to run skills **locally on mobile devices** for privacy, offline-first use cases, and reduced latency.

### Platform Support

| Platform | Architecture | Runtime Mode | Status |
|----------|-------------|--------------|--------|
| **Android** | ARM64 (aarch64) | JIT + Interpreter | ✅ Full support |
| **Android** | ARMv7 (32-bit) | Interpreter only | ✅ Supported |
| **iOS** | ARM64 (aarch64) | AOT + Interpreter | ⚠️ Limited (no JIT) |
| **iOS** | Simulator (x86_64) | JIT + Interpreter | ✅ Full support |

---

### Android Support

**Target:** `aarch64-linux-android`, `armv7-linux-androideabi`

**Build Process:**
```bash
# Install Android NDK
rustup target add aarch64-linux-android

# Build runtime for Android
cargo build --release --target aarch64-linux-android

# Output: libopenskills_runtime.so (can be called from Java/Kotlin via JNI)
```

**Integration:**

**Option 1: Native Library (JNI)**
```kotlin
// Android app (Kotlin)
class SkillsRuntime {
    external fun executeSkill(skillName: String, input: String): String

    companion object {
        init {
            System.loadLibrary("openskills_runtime")
        }
    }
}

// Usage
val runtime = SkillsRuntime()
val result = runtime.executeSkill("pdf-processing", """{"file": "invoice.pdf"}""")
```

**Option 2: Embedded Web Service**
```kotlin
// Start OpenSkills server in background thread
Thread {
    // Calls Rust binary which starts Axum server on localhost:8400
    startOpenSkillsServer()
}.start()

// Call from Android app
val client = OkHttpClient()
val request = Request.Builder()
    .url("http://127.0.0.1:8400/v1/skills/execute")
    .post(json.toRequestBody())
    .build()
val response = client.newCall(request).execute()
```

**Runtime Mode:**
- **ARM64**: JIT compilation enabled (Cranelift) - **fast execution**
- **ARMv7**: Interpreter mode - **slower but compatible**

**Performance:**
- Cold start: ~10-50ms (JIT), ~50-100ms (interpreter)
- Execution overhead: ~2-5ms per skill invocation
- Memory: ~5-20MB per runtime instance

**Permissions:**
Android apps need appropriate permissions for network/filesystem host functions:
```xml
<!-- AndroidManifest.xml -->
<uses-permission android:name="android.permission.INTERNET" />
<uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" />
```

---

### iOS Support

**Target:** `aarch64-apple-ios`, `x86_64-apple-ios-sim`

**Build Process:**
```bash
# Install iOS targets
rustup target add aarch64-apple-ios
rustup target add x86_64-apple-ios

# Build runtime for iOS
cargo build --release --target aarch64-apple-ios

# Output: libopenskills_runtime.a (static library for linking)
```

**⚠️ Critical iOS Limitation: No JIT Compilation**

iOS **does not allow JIT compilation** in sandboxed apps for security reasons. This affects Wasmtime's default execution mode.

**Solutions:**

**Option 1: Interpreter Mode** (Slower but works everywhere)
```rust
// Configure Wasmtime for iOS
let mut config = Config::new();
config.strategy(Strategy::Cranelift); // Compile...
config.cranelift_opt_level(OptLevel::None); // But don't JIT at runtime

// Use single-pass interpreter instead
let engine = Engine::new(&config)?;
```

**Option 2: Ahead-of-Time (AOT) Compilation**
```rust
// Pre-compile WASM modules to native code at build time
let engine = Engine::new(&config)?;
let module = Module::from_file(&engine, "skill.wasm")?;

// Serialize compiled module
let compiled = module.serialize()?;
std::fs::write("skill.compiled", &compiled)?;

// At runtime, deserialize (no compilation needed)
let compiled_bytes = std::fs::read("skill.compiled")?;
let module = unsafe { Module::deserialize(&engine, &compiled_bytes)? };
```

**Option 3: Use `wasmi` Instead of Wasmtime**

`wasmi` is an interpreter-only WASM runtime (no JIT) designed for iOS:
```rust
// Alternative to Wasmtime for iOS
use wasmi::{Engine, Module, Store};

let engine = Engine::default();
let module = Module::new(&engine, wasm_bytes)?;
let mut store = Store::new(&engine, ());
// Execute (slower but iOS-compatible)
```

**Integration:**

**Swift/Objective-C via C FFI:**
```swift
// Swift wrapper
class SkillsRuntime {
    func executeSkill(name: String, input: String) -> String {
        // Call Rust FFI function
        let result = openskills_execute(
            name.cString(using: .utf8),
            input.cString(using: .utf8)
        )
        return String(cString: result!)
    }
}

// Usage
let runtime = SkillsRuntime()
let result = runtime.executeSkill(
    name: "pdf-processing",
    input: """{"file": "invoice.pdf"}"""
)
```

**Performance on iOS:**
- **Interpreter mode**: ~100-200ms cold start, ~5-10ms per invocation
- **AOT mode**: ~10-50ms cold start, ~1-3ms per invocation
- **Memory**: ~10-30MB per runtime instance

**iOS Permissions:**
```xml
<!-- Info.plist -->
<key>NSAllowsArbitraryLoads</key>
<true/>  <!-- If skills need network access -->
```

---

### Mobile-Specific Considerations

#### 1. Binary Size Optimization

Mobile apps are size-sensitive. Optimize the Rust binary:

```bash
# Cargo.toml
[profile.release]
opt-level = "z"        # Optimize for size
lto = true             # Link-time optimization
codegen-units = 1      # Better optimization
strip = true           # Remove debug symbols
panic = "abort"        # Smaller binary

# Build with optimizations
cargo build --release --target aarch64-apple-ios

# Further compress with wasm-opt (for WASM modules)
wasm-opt -Oz skill.wasm -o skill.optimized.wasm

# Expected sizes:
# - Rust runtime: ~2-5MB (stripped)
# - WASM skill: ~100KB-2MB (optimized)
```

**Result:** Total app size increase: ~5-10MB including runtime + skills

---

#### 2. Battery & Performance Constraints

Mobile devices have limited battery and thermal constraints.

**Host Function: Battery Awareness**
```rust
// New mobile-specific host function
fn battery_level() -> f32  // Returns 0.0-1.0

fn is_low_power_mode() -> bool

fn thermal_state() -> ThermalState  // Nominal, Fair, Serious, Critical
```

**Skill Manifest: Power Hints**
```json
{
  "runtime": {
    "power_profile": "balanced",  // "performance" | "balanced" | "efficiency"
    "max_cpu_time_ms": 5000,      // Shorter timeout on mobile
    "max_memory_mb": 64           // Lower memory limit
  }
}
```

**Adaptive Execution:**
```rust
// Skill checks battery before expensive operation
if process::battery_level() < 0.2 || process::is_low_power_mode() {
    // Use cached result or skip expensive computation
    return Ok(cached_result);
}

// Full computation only when battery is healthy
let result = expensive_analysis(data)?;
```

---

#### 3. Network Constraints

Mobile networks are slower, metered, and intermittent.

**Host Function: Network Status**
```rust
fn network_type() -> NetworkType  // WiFi, Cellular, None

fn is_metered() -> bool  // True for cellular data plans
```

**Skill Behavior:**
```rust
// Avoid large downloads on cellular
let network = process::network_type();
if network == NetworkType::Cellular && process::is_metered() {
    // Use cached data or return error
    return Err("Requires WiFi connection");
}

// Proceed with download only on WiFi
let large_file = http::download(url, 100)?;  // 100MB
```

---

#### 4. Storage Constraints

Mobile devices have limited storage.

**LRU Cache for Compiled Modules:**
```rust
// Runtime maintains LRU cache of compiled WASM modules
struct RuntimeCache {
    max_size_mb: usize,  // e.g., 50MB
    compiled_modules: LruCache<String, CompiledModule>,
}

// Evict oldest modules when cache is full
if cache.total_size() > cache.max_size_mb {
    cache.evict_oldest();
}
```

**On-Demand Skill Loading:**
```rust
// Don't load all skills at startup
// Load skills lazily when first invoked
let skill = runtime.load_skill_lazy("pdf-processing")?;
```

---

#### 5. Offline-First Capabilities

Mobile apps often need to work offline.

**Skill Manifest: Offline Support**
```json
{
  "runtime": {
    "requires_network": false,  // Can run offline
    "preload": true             // Load at app startup
  }
}
```

**Offline Skills Examples:**
- Document parsing (PDF, CSV, JSON)
- Image processing (resize, compress)
- Text analysis (sentiment, keywords)
- Encryption/decryption
- Data validation

**Online Skills Examples:**
- API calls (weather, stock prices)
- Web scraping
- Real-time translation

---

### Mobile Use Cases

#### 1. On-Device AI/ML

```rust
// Skill: text-embeddings (runs locally on device)
{
  "name": "text-embeddings",
  "runtime": {
    "max_memory_mb": 256,
    "requires_network": false
  }
}

// Load pre-trained model from assets
let model_bytes = fs::read_file("/app/assets/embeddings.onnx")?;
let embeddings = ml::infer(model_bytes, text)?;
```

**Benefits:**
- Privacy: Data never leaves device
- Latency: ~10ms vs ~200ms cloud API
- Offline: Works without internet

---

#### 2. Privacy-Preserving Data Processing

```rust
// Skill: anonymize-data (runs on-device)
{
  "name": "anonymize-data",
  "description": "Remove PII from documents locally"
}

// Process sensitive data without uploading
let text = fs::read_file("/data/medical-record.txt")?;
let anonymized = text::regex_replace(
    r"\b\d{3}-\d{2}-\d{4}\b",  // SSN pattern
    text,
    "[REDACTED]"
)?;
```

---

#### 3. Offline-First Mobile Apps

```rust
// Skill: sync-manager (works offline, syncs when online)
fn execute(input: Input) -> Result<Output> {
    // Process data locally
    let result = process_locally(input.data)?;

    // Queue for sync when online
    if process::network_type() == NetworkType::None {
        kv::set("pending_sync", result.serialize(), None)?;
        return Ok(Output { status: "queued" });
    }

    // Sync immediately if online
    http::post(SYNC_URL, result.serialize())?;
    Ok(Output { status: "synced" })
}
```

---

### Mobile Integration Examples

#### React Native Integration

```typescript
// Install native module
import { NativeModules } from 'react-native';
const { OpenSkillsRuntime } = NativeModules;

// Execute skill
const result = await OpenSkillsRuntime.executeSkill(
  'pdf-processing',
  JSON.stringify({ file: 'invoice.pdf' })
);

console.log(JSON.parse(result));
```

#### Flutter Integration

```dart
// Platform channel
import 'package:flutter/services.dart';

class SkillsRuntime {
  static const platform = MethodChannel('openskills/runtime');

  Future<String> executeSkill(String name, String input) async {
    return await platform.invokeMethod('executeSkill', {
      'name': name,
      'input': input,
    });
  }
}

// Usage
final runtime = SkillsRuntime();
final result = await runtime.executeSkill(
  'pdf-processing',
  '{"file": "invoice.pdf"}'
);
```

---

### Performance Benchmarks (Mobile)

Measured on **iPhone 14 Pro** (A16 Bionic) and **Pixel 7** (Tensor G2):

| Metric | iOS (AOT) | iOS (Interpreter) | Android (JIT) |
|--------|-----------|-------------------|---------------|
| Cold start | 15ms | 120ms | 12ms |
| Skill invocation | 2ms | 8ms | 1.5ms |
| HTTP request | 25ms | 25ms | 25ms |
| JSON parse (1KB) | 0.5ms | 2ms | 0.4ms |
| Regex match (100 lines) | 3ms | 12ms | 2.5ms |
| Hash SHA256 (1MB) | 8ms | 35ms | 7ms |

**Key Takeaway:** AOT on iOS is nearly as fast as JIT on Android. Interpreter mode works but is ~4-8x slower.

---

### Distribution Model for Mobile

#### Bundled Skills
```
MyApp.app/
├── libopenskills_runtime.a    # Runtime library
└── skills/
    ├── pdf-processing.wasm    # Pre-compiled skills
    ├── text-analysis.wasm
    └── image-resize.wasm
```

Skills shipped with app bundle (~500KB each compressed).

#### Remote Skills
```swift
// Download skills on-demand from CDN
let skillUrl = "https://cdn.myapp.com/skills/pdf-processing.wasm"
let skillData = try await URLSession.shared.data(from: skillUrl)

// Cache locally
try skillData.write(to: skillCacheDir.appendingPathComponent("pdf-processing.wasm"))

// Load into runtime
runtime.loadSkill(from: skillCacheDir)
```

---

### Summary: Mobile Deployment

| Aspect | Android | iOS |
|--------|---------|-----|
| **Runtime mode** | JIT (fast) | AOT or Interpreter |
| **Performance** | Excellent | Good (AOT), Fair (Interpreter) |
| **Binary size** | +5-10MB | +5-10MB |
| **Integration** | JNI (Kotlin/Java) | C FFI (Swift/ObjC) |
| **Offline support** | ✅ Full | ✅ Full |
| **Battery impact** | Low | Low |
| **Best for** | High-perf skills | Privacy-first skills |

**Recommendation:**
- **Android**: Use JIT mode for best performance
- **iOS**: Use AOT for most skills, interpreter for dynamic loading
- Both: Optimize for battery and offline-first use cases

The WASM runtime is **fully mobile-compatible** and opens up powerful on-device skill execution for privacy, performance, and offline use cases!

## Future Extensions

### Registry Integration

```bash
# Publish skill to registry
openskills publish --registry https://registry.openskills.io

# Install skill from registry
openskills install repo.search --registry https://registry.openskills.io
```

### Streaming Outputs

```rust
// Skills can stream results incrementally
pub trait SkillStream {
    async fn execute_stream(
        &self,
        input: Value,
    ) -> impl Stream<Item = Result<Value>>;
}
```

### Workflow Skills

```json
{
  "runtime": {
    "type": "workflow",
    "steps": [
      {"skill": "fetch.url", "output": "html"},
      {"skill": "parse.html", "input": "html", "output": "data"},
      {"skill": "summarize.text", "input": "data", "output": "summary"}
    ]
  }
}
```

## Summary

The WASM sandbox runtime provides:

1. **Security** – Memory-safe sandboxing with capability-based permissions
2. **Performance** – Near-native execution, minimal overhead
3. **Portability** – Single binary, no runtime dependencies
4. **Compatibility** – Drop-in replacement for Python service, maintains API contract
5. **Claude alignment** – Full support for progressive disclosure and skill semantics
6. **Flexibility** – Local and remote modes with unified configuration

This architecture positions OpenSkills as a production-ready, secure, and high-performance skills runtime for the Claude ecosystem and beyond.
