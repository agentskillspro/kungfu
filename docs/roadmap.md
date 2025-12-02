# Roadmap

## Phase 0 – Research ✅
- Document Claude Skills semantics.
- Define wrapper requirements and service API (this repo).

## Phase 1 – Python Prototype ✅
- Build the Python Local Skills Service with `/v1/skills`, `/v1/skills/content`, `/v1/skills/execute`, and `/v1/skills/execute-script`.
- Add a sample skill catalog (`skills/demo-echo`) and CLI for local dev flows.
- Ship the Python `openskills` client that wraps OpenAI Chat Completions.

**Note:** The Python service served as a prototype to validate the API contract. It will be deprecated once the Rust runtime is stable.

---

## Phase 2 – Rust WASM Runtime 🚧

**Priority:** This is the core of OpenSkills. Single static binary, secure sandboxing, production-ready deployment.

**Architecture:** See `docs/wasm-runtime-architecture.md` for full design details.

### 2.1 – Project Foundation ✅
- [x] Initialize Rust workspace (`openskills-runtime/`)
- [x] Set up Cargo.toml with dependencies (wasmtime, axum, tokio, serde)
- [x] Configure CI/CD (GitHub Actions: build, test, lint, release)
- [x] Cross-compilation targets: Linux (x86_64, aarch64), macOS (x86_64, aarch64), Windows (x86_64)
- [x] Basic CLI structure with `clap`

**Deliverables:**
- ✅ `cargo build` produces working binary (10.6MB)
- ✅ CI pipeline configured (`.github/workflows/ci.yml`)
- ✅ Release workflow for multi-platform binaries (`.github/workflows/release.yml`)

### 2.2 – Core WASM Runtime ✅
- [x] Wasmtime integration and engine configuration
- [x] WASM module loading, validation, and compilation
- [x] Sandbox context with capability-based permissions
- [x] Resource limits: fuel metering, memory caps, timeouts
- [x] Execute function interface (`execute(input_json) -> output_json`)

**Deliverables:**
- ✅ Can load and execute a simple WASM skill
- ✅ Resource limits enforced
- ✅ Unit tests for sandbox isolation (12 tests in runtime.rs)

### 2.3 – Skill Registry ✅
- [x] `skill.json` manifest parser and validator
- [x] Filesystem-based skill loading from `--skills-dir`
- [x] Skill metadata extraction (name, description, input_schema, output_schema)
- [x] LRU cache for compiled WASM modules
- [x] Hot reload: file watcher for skill directory changes

**Deliverables:**
- ✅ Skills discovered from filesystem
- ✅ Compiled modules cached
- ✅ Changes detected and reloaded

### 2.4 – REST API Server ✅
- [x] Axum web server with configurable host/port
- [x] `GET /v1/skills` – List available skills (Level 1 metadata)
- [x] `POST /v1/skills/execute` – Execute skill in sandbox
- [x] `GET /v1/skills/content` – Fetch SKILL.md or resources (Level 2/3)
- [x] `GET /health` – Health check endpoint
- [x] Request/response JSON serialization
- [x] Error handling and structured error responses

**Deliverables:**
- ✅ REST API matches Python service contract
- Existing SDK wrappers work without changes
- ✅ Integration tests against API (`tests/api_integration.rs`)

### 2.5 – Host Functions (Essential) ✅
- [ ] `http.get`, `http.post`, `http.request` – HTTP client (async, planned)
- [x] `json.parse`, `json.stringify` – JSON handling (via serde in skill)
- [x] `log.info`, `log.warn`, `log.error`, `log.debug` – Structured logging
- [x] `env.get` – Environment variable access (declared in manifest)
- [x] `time.now` – Current timestamp
- [ ] `crypto.hash` – SHA256/SHA512 hashing (Phase 3)

**Deliverables:**
- ✅ Skills can log messages at different levels
- ✅ Skills can access allowed env vars
- ✅ Skills can get current timestamp
- Skills can make HTTP requests (async, deferred to Phase 3)

### 2.6 – Configuration & Local Mode ✅
- [x] TOML configuration file support (`openskills.toml`)
- [x] CLI flags: `--skills-dir`, `--port`, `--config`
- [x] Local mode defaults (localhost, no auth, hot reload enabled)
- [x] Graceful shutdown handling
- [x] Structured logging to stdout (JSON format option)

**Deliverables:**
- ✅ `./openskills serve --skills-dir ./skills` works
- ✅ Configuration via file or flags
- ✅ Developer-friendly logging

### 2.7 – First Skill: Demo Echo (Rust) ✅
- [x] Port `demo-echo` skill to Rust WASM
- [x] Build script for `wasm32-wasip1` target
- [x] Validate end-to-end: load → execute → return result
- [x] Document skill authoring workflow

**Deliverables:**
- ✅ Working Rust skill example (91KB WASM)
- ✅ Build instructions
- ✅ Verified with REST API

### 2.8 – Skill Package Manager (brew-style) ✅

**Goal:** Make `openskills` a complete package manager for skills, similar to Homebrew or Cargo.

#### Registry Index (SQLite) ✅
- [x] Define SQLite schema for skill index (name, version, description, author, downloads, checksum, dependencies)
- [x] `openskills update` – Pull latest `index.db` from central registry
- [x] Local SQLite storage in `~/.openskills/index.db`
- [ ] Incremental updates (delta sync or versioned snapshots)

#### Search & Discovery ✅
- [x] `openskills search <query>` – Full-text search across name, description, tags
- [x] `openskills info <skill>` – Show detailed skill metadata (via search)
- [x] `openskills list` – List installed skills
- [x] `openskills list --available` – List all skills in registry

#### Install & Manage ✅
- [x] `openskills install <skill>[@version]` – Download and install skill from registry
- [x] `openskills uninstall <skill>` – Remove installed skill
- [x] `openskills upgrade [skill]` – Upgrade specific skill or all skills
- [x] `openskills pin <skill>` – Lock skill to current version
- [x] Skill storage in `~/.openskills/skills/<name>/<version>/`

#### Dependency Resolution ✅
- [x] Parse skill dependencies from `skill.json`
- [x] Topological sort for install order
- [x] Circular dependency detection
- [x] `openskills deps <skill>` - Show dependency tree
- [x] `openskills deps <skill> --check` - Check if dependencies installed
- [x] `openskills install <skill>` - Install with dependencies (default)
- [x] `openskills install <skill> --no-deps` - Skip dependencies
- [ ] Version constraint solving (semver ranges: `^1.0`, `~1.2`, `>=1.0 <2.0`)
- [ ] Conflict detection and resolution

#### Registry Protocol
- [ ] HTTPS endpoint for index download: `GET /index.db`
- [ ] Skill package download: `GET /skills/<name>/<version>.zip`
- [ ] Checksums (SHA256) for integrity verification
- [ ] Optional: GPG signature verification

#### Configuration
- [ ] Default registry URL in config (`registry.openskills.io`)
- [ ] Multiple registry support (like npm scopes)
- [ ] Offline mode (use cached index)
- [ ] Proxy support

**Deliverables:**
- `openskills update && openskills search pdf && openskills install pdf-tools` workflow
- Local SQLite index with fast search
- Versioned skill installation
- Dependency resolution

**CLI Summary:**
```
openskills update                    # Sync registry index
openskills search <query>            # Search skills
openskills info <skill>              # Show skill details
openskills install <skill>[@ver]     # Install skill
openskills uninstall <skill>         # Remove skill
openskills upgrade [skill]           # Upgrade skills
openskills list [--available]        # List skills
openskills pin/unpin <skill>         # Version locking
```

### 2.9 – Doctor & Diagnostics ✅

**Goal:** Help users diagnose and fix environment issues (like `brew doctor`).

#### Health Checks ✅
- [x] `openskills doctor` – Run all diagnostic checks
- [x] Check WASM runtime is working (compile & execute test module)
- [x] Check skills directory exists and is readable
- [x] Check installed skills are valid (manifest, wasm file)
- [ ] Check registry connectivity
- [x] Check disk space for skills storage
- [x] Check for orphaned/broken skill installations
- [x] Check wasm32-wasip1 target installed

#### Environment Info ✅
- [x] `openskills doctor --env` – Show environment details
- [x] OS, architecture, binary version
- [x] Skills directory location and size
- [x] Index database status (last sync, size)
- [x] Installed skills summary
- [x] Configuration file location and validity

#### Repair ✅
- [x] `openskills doctor --fix` – Auto-fix common issues
- [x] Remove broken skill installations
- [x] Install wasm32-wasip1 target if missing
- [ ] Rebuild corrupted index cache
- [ ] Reset configuration to defaults

**CLI Summary:**
```
openskills doctor              # Run diagnostics
openskills doctor --env        # Show environment info
openskills doctor --fix        # Auto-fix issues
```

### 2.10 – Skill Authoring ✅

**Goal:** Scaffold, develop, and package skills locally.

#### Scaffolding ✅
- [x] `openskills new <name>` – Create new skill from template
- [x] `--template rust` – Rust WASM skill (default)
- [x] `--template python` – Python skill (Pyodide)
- [x] `--template js` – JavaScript skill (QuickJS)
- [x] Generate `skill.json`, `SKILL.md`, source files, build script

#### Building ✅
- [x] `openskills build [skill-dir]` – Compile skill to WASM
- [x] Auto-detect source language from project structure
- [x] Rust: `cargo build --target wasm32-wasip1`
- [ ] Python: Bundle with Pyodide runtime
- [ ] JavaScript: Bundle with QuickJS runtime
- [x] Output `skill.wasm` to skill directory

#### Packaging ✅
- [x] `openskills package [skill-dir]` – Create distributable `.zip`
- [x] Include `skill.json`, `skill.wasm`, `SKILL.md`, resources
- [x] Generate SHA256 checksum
- [x] Validate package structure before creating

#### Validation ✅
- [x] `openskills validate [skill-dir|skill.wasm]` – Validate skill
- [x] Check `skill.json` schema compliance
- [x] Validate WASM module exports correct interface (alloc, execute, memory)
- [x] Check `input_schema` is valid JSON Schema (object type)
- [x] Validate WASM imports are from known modules (openskills, wasi)
- [ ] Verify SKILL.md frontmatter matches manifest

**CLI Summary:**
```
openskills new <name> [--template rust|python|js]
openskills build [skill-dir]
openskills package [skill-dir]
openskills validate [skill-dir|skill.wasm]
```

### 2.11 – Skill Testing ✅

**Goal:** Test skills locally before publishing.

#### Local Execution ✅
- [x] `openskills run <skill> [--input '{}']` – Execute skill once
- [x] `openskills run <skill> --input-file input.json` – Input from file
- [x] Show output, logs, execution metrics (duration, fuel, memory)
- [x] `--verbose` for detailed execution trace

#### Test Suites ✅
- [x] `openskills test [skill-dir]` – Run skill test suite
- [x] Look for `tests/` directory in skill
- [x] Test file format: `test_*.json` with input/expected output pairs
- [x] Support snapshot testing (record expected outputs)
- [x] `openskills test --update-snapshots` – Update expected outputs

#### Test File Format
```json
// tests/test_basic.json
{
  "name": "basic echo test",
  "input": {"message": "hello"},
  "expected_output": {"echoed": "hello"},
  "expected_status": "ok"
}
```

#### Interactive REPL ✅
- [x] `openskills repl <skill>` – Interactive skill testing
- [x] Enter JSON input, see output immediately
- [ ] History and tab completion
- [x] `.help`, `.clear`, `.exit` commands

#### Benchmarking ✅
- [x] `openskills bench <skill> [--iterations 100]` – Performance testing
- [x] Measure: cold start, warm execution, memory usage
- [x] Output: min, max, mean, p50, p95, p99
- [x] `--output json` for CI integration

**CLI Summary:**
```
openskills run <skill> --input '{}'      # Execute once
openskills test [skill-dir]              # Run test suite
openskills test --update-snapshots       # Update expected outputs
openskills repl <skill>                  # Interactive testing
openskills bench <skill> --iterations N  # Performance testing
```

---

## Complete CLI Reference (Phase 2)

```
# Runtime
openskills serve [--skills-dir] [--port]    # Start runtime server
openskills info                              # Show runtime info

# Package Management
openskills update                            # Sync registry index
openskills search <query>                    # Search skills
openskills install <skill>[@version]         # Install skill
openskills uninstall <skill>                 # Remove skill
openskills upgrade [skill]                   # Upgrade skills
openskills list [--available]                # List skills

# Authoring
openskills new <name> [--template]           # Create new skill
openskills build [skill-dir]                 # Compile to WASM
openskills package [skill-dir]               # Create .zip bundle
openskills validate [skill-dir]              # Validate skill

# Testing
openskills run <skill> --input '{}'          # Execute skill
openskills test [skill-dir]                  # Run test suite
openskills repl <skill>                      # Interactive REPL
openskills bench <skill>                     # Benchmark skill

# Diagnostics
openskills doctor                            # Run diagnostics
openskills doctor --fix                      # Auto-fix issues
```

---

## Phase 3 – Production Features

### 3.1 – Remote Mode & Security ✅
- [x] TLS support (cert/key configuration via `--tls-cert` and `--tls-key`)
- [x] API key authentication middleware (`X-API-Key` header, `--api-key` flag)
- [x] Rate limiting per API key (configurable requests/second and burst size)
- [x] CORS configuration (permissive by default, configurable)
- [ ] Request size limits

### 3.2 – Observability ✅
- [ ] OpenTelemetry tracing integration
- [x] Prometheus metrics endpoint (`/metrics`, enabled with `--enable-metrics`)
- [x] Skill execution metrics: duration, fuel, memory, status
- [x] Audit logging (skill invocations with session context, `--audit-file`)

### 3.3 – Advanced Host Functions
- [ ] `fs.read_file`, `fs.write_file`, `fs.list_dir` – Filesystem (capability-gated)
- [ ] `kv.get`, `kv.set`, `kv.delete` – Key-value storage
- [ ] `text.regex_match`, `text.regex_replace` – Text processing
- [ ] `crypto.hmac`, `crypto.aes_encrypt` – Cryptography
- [ ] `secret.get` – Secrets manager integration

### 3.4 – Multi-Source Skill Loading
- [ ] Git repository source (clone and watch branch)
- [ ] HTTP/HTTPS URL source (download skill packages)
- [ ] Skill registry client (future registry integration)

### 3.5 – Deployment Artifacts ✅
- [x] Dockerfile with multi-stage build (`openskills-runtime/Dockerfile`)
- [x] docker-compose.yml for local/dev deployments (`openskills-runtime/docker-compose.yml`)
- [x] docker-compose.prod.yml for production deployments
- [ ] Kubernetes Helm chart
- [x] systemd service file for Linux deployments (`openskills-runtime/openskills.service`)

---

## Phase 4 – SDK Wrappers

**Note:** SDK wrappers connect to the runtime via REST API. They work with both Python (deprecated) and Rust backends.

### 4.1 – Anthropic SDK Wrapper (`anthropic-openskills`)
- [ ] Project scaffolding and CI/CD
- [ ] Skills Service HTTP client (sync + async)
- [ ] Extended `Anthropic` client with skill injection
- [ ] Tool execution loop with automatic skill calls
- [ ] Skill filtering (allow/deny lists)
- [ ] Prompt caching support
- [ ] PyPI release

**Architecture:** See `docs/anthropic-wrapper.md`

### 4.2 – Node/TypeScript Wrapper (`@openskills/client`)
- [ ] TypeScript package structure
- [ ] Skills Service client
- [ ] OpenAI SDK wrapper with skill injection
- [ ] Streaming support
- [ ] npm release

### 4.3 – OpenAI Responses API Support
- [ ] Responses API adapter
- [ ] Azure OpenAI quirks handling
- [ ] Streaming mode with tool events

---

## Phase 4b – Multi-Provider Compatibility Push

**Goal:** Be able to truthfully claim "drop-in Claude Skills support for every non-Anthropic stack." This phase stitches together service hardening, provider-specific shims, and compatibility testing.

### 4b.1 – Service Certification Suite ✅
- [x] Build a conformance harness that exercises `/v1/skills`, `/v1/skills/content`, `/v1/skills/execute`, `/v1/skills/execute-script`, `/v1/skills/validate` against the reference catalog.
- [x] 31 conformance tests covering all endpoints (run with `cargo test --test conformance_suite`)
- [ ] Require every wrapper to pass the suite before release.
- [ ] Publish the compatibility matrix (provider × wrapper × model) in docs.

### 4b.2 – Wrapper Matrix
- [ ] Extend Python wrapper core to support Azure OpenAI, LiteLLM, and vLLM targets (OpenAI-compatible surface).
- [ ] Ship Anthropic (`anthropic-openskills`) and Node/TypeScript (`@openskills/client`) wrappers with the same policy/hooks API.
- [ ] Add Cohere, Mistral, and Gemini adapters using their native tool interfaces where OpenAI compatibility isn’t available.

### 4b.3 – Reference Deployments
- [ ] Provide Docker Compose / Helm bundles pairing the runtime with each gateway (Azure OpenAI, LiteLLM, vLLM, Ollama).
- [ ] Publish quickstarts per provider (env vars, auth, known quirks).

### 4b.4 – Messaging & Governance
- [ ] Update README and docs once the matrix passes the suite.
- [ ] Maintain the matrix as part of release tooling (fail CI if coverage regresses).

---

## Phase 5 – Skill Authoring Tools

### 5.1 – CLI Build Command
- [ ] `openskills build <skill-dir>` – Compile skill to WASM
- [ ] Rust source support (native)
- [ ] Python source support (via Pyodide)
- [ ] JavaScript source support (via QuickJS)
- [ ] Auto-generate `skill.json` from source annotations

### 5.2 – CLI Package & Publish
- [ ] `openskills package <skill-dir>` – Create distributable zip bundle
- [ ] `openskills validate <skill.wasm>` – Validate against WIT interface
- [ ] `openskills publish` – Publish to registry (authenticates with registry, uploads package)
- [ ] `openskills login` – Authenticate with registry

### 5.3 – Developer Experience
- [ ] VS Code extension for skill authoring
- [ ] JSON Schema for `skill.json` (IDE autocomplete)
- [ ] Skill template generator (`openskills new <name> [--template rust|python|js]`)

---

## Phase 6 – Registry Service (Server-Side)

**Note:** Phase 2.8 covers the client-side package manager. This phase covers the server-side registry service.

### 6.1 – Registry Backend
- [ ] Registry service (Rust/Axum or separate project)
- [ ] PostgreSQL for metadata storage
- [ ] S3-compatible storage for skill packages
- [ ] SQLite index generation and serving

### 6.2 – Registry API
- [ ] `POST /publish` – Upload new skill version (authenticated)
- [ ] `GET /index.db` – Download skill index
- [ ] `GET /skills/<name>/<version>.zip` – Download skill package
- [ ] `GET /skills/<name>/versions` – List versions
- [ ] API key management

### 6.3 – Registry Features
- [ ] Skill signing and verification (GPG/minisign)
- [ ] Download statistics
- [ ] Deprecation notices
- [ ] Namespace/scope support (@org/skill-name)
- [ ] Skill categories and tags

---

## Phase 7 – Advanced Features

### 7.1 – Streaming Outputs
- [ ] Skill streaming interface (`execute_stream`)
- [ ] Server-sent events for incremental results
- [ ] SDK wrapper streaming support

### 7.2 – Workflow Skills
- [ ] Workflow runtime type (DAG of skill calls)
- [ ] Step composition in `skill.json`
- [ ] Parallel execution support

---

## Phase 8 – Platform Expansion

### 8.1 – Mobile Support
- [ ] Android build target (aarch64-linux-android)
- [ ] iOS build target (aarch64-apple-ios) with AOT
- [ ] React Native / Flutter integration examples

### 8.2 – Edge Deployment
- [ ] Cloudflare Workers compatibility
- [ ] AWS Lambda deployment package
- [ ] Embedded device support (ARM)

### 8.3 – Multi-Provider Coverage
- [ ] LiteLLM integration example
- [ ] Ollama integration example
- [ ] vLLM integration example

---

## Phase 9 – Community & Governance

- [ ] Contribution guidelines and issue templates
- [ ] Architecture decision records (ADRs)
- [ ] Example gallery (retrieval, code review, automation)
- [ ] Performance benchmarks
- [ ] Security audit

---

## Migration Path

### From Python Service to Rust Runtime

1. **API Contract Preserved**: Same REST endpoints, same request/response format
2. **SDK Wrappers Unchanged**: Point to new runtime URL, everything works
3. **Dual-Mode Period**: Run both services during transition
4. **Skill Migration**: Python scripts → Pyodide WASM or rewrite in Rust

### Timeline

| Phase | Status | Priority |
|-------|--------|----------|
| Phase 0 – Research | ✅ Complete | - |
| Phase 1 – Python Prototype | ✅ Complete | - |
| **Phase 2 – Rust Runtime + Package Manager** | 🚧 Active | **HIGH** |
| Phase 3 – Production Features | ⏳ Next | HIGH |
| Phase 4 – SDK Wrappers | ⏳ Planned | MEDIUM |
| Phase 5 – Authoring Tools | ⏳ Planned | MEDIUM |
| Phase 6 – Registry Service | ⏳ Planned | MEDIUM |
| Phase 7 – Advanced Features | ⏳ Future | LOW |
| Phase 8 – Platform Expansion | ⏳ Future | LOW |
| Phase 9 – Community | ⏳ Future | LOW |

---

## Success Metrics

### Phase 2 (Rust Runtime + Package Manager)
- [x] Single binary < 20MB (stripped) → **10.6MB achieved**
- [x] Cold start < 50ms
- [x] Skill invocation overhead < 5ms → **~0.13ms achieved (7,500+ exec/sec)**
- [ ] Memory per skill < 10MB
- [x] All Python service API endpoints implemented
- [ ] Existing SDK wrappers work without modification
- [x] `openskills search` returns results in < 100ms (local SQLite)
- [ ] `openskills install` downloads and installs skill in < 5s
- [ ] Index sync completes in < 10s for 1000+ skills

### Phase 3 (Production)
- [ ] TLS and auth working
- [ ] Observability integrated
- [ ] Docker/K8s deployment tested
- [ ] 99.9% uptime in production

### Phase 4 (SDK Wrappers)
- [ ] Anthropic wrapper on PyPI
- [ ] Node wrapper on npm
- [ ] 90%+ test coverage
- [ ] 5+ working examples each
