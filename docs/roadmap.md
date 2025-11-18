# Roadmap

## Phase 0 – Research ✅
- Document Claude Skills semantics.
- Define wrapper requirements and service API (this repo).

## Phase 1 – Local-first foundations ✅
- Build the Python Local Skills Service with `/v1/skills`, `/v1/skills/content`, `/v1/skills/execute`, and `/v1/skills/execute-script`.
- Add a sample skill catalog (`skills/demo-echo`) and CLI for local dev flows.
- Ship the Python `openskills` client that wraps OpenAI Chat Completions.

## Phase 2 – Multi-language wrappers ⏳
- Publish the Node/TypeScript wrapper (`@openskills/client`) with parity to the Python version.
- Add adapters for the OpenAI Responses API, streaming, and Azure OpenAI quirks.
- Release JSON Schema definitions for `skill.json` / policy configs to keep SDKs consistent.

## Phase A – Anthropic SDK Wrapper 🚧
**Architecture:** See `docs/anthropic-wrapper.md` for full design details.
**Roadmap:** See `docs/anthropic-wrapper-roadmap.md` for implementation plan.

Build `anthropic-openskills` Python package that extends the official Anthropic SDK to support OpenSkills.

### A1 – Core Client Foundation (Week 1-2)
- Project scaffolding and CI/CD setup
- Skills Service HTTP client (sync + async)
- Type definitions and exception hierarchy
- Comprehensive unit tests

### A2 – Client Extension (Week 3)
- Extended `Anthropic` client with skill injection
- Extended `Messages` resource with automatic tool execution
- Skill filtering (allow/deny lists)
- Multi-turn conversation support

### A3 – Advanced Features (Week 4)
- Tool execution helpers and utilities
- Prompt caching support for skill definitions
- Progressive disclosure (lazy SKILL.md loading)
- Streaming mode integration

### A4 – Observability & Production Readiness (Week 5)
- OpenTelemetry instrumentation
- Error handling and circuit breaker
- Security validation and audit logging
- Graceful degradation when service unavailable

### A5 – Testing & Examples (Week 6)
- Comprehensive test suite (90%+ coverage)
- Integration tests with live Skills Service
- 7+ example applications covering key patterns
- Performance benchmarks

### A6 – Documentation & Release (Week 7-8)
- Full documentation site with API reference
- User guides and migration docs
- PyPI package release (v0.1.0)
- Integration with main OpenSkills project

**Key Advantage**: Anthropic SDK wrapper is **simpler** than OpenAI wrapper because Anthropic's native tool format matches OpenSkills skill definitions perfectly—no translation needed!

## Phase 3 – WASM Sandbox Runtime (Rust Binary)
**Architecture:** See `docs/wasm-runtime-architecture.md` for full design details.

### 3.1 – Core WASM Runtime Foundation
- Build Rust binary with Wasmtime/Wasmer integration for secure skill execution
- Implement skill loading, compilation, caching, and sandboxed execution
- Add resource limits (fuel metering, memory caps, timeouts)
- Preserve REST API compatibility with Phase 1-2 Python service
- Support capability-based security (network, filesystem, env vars)

### 3.2 – Skill Authoring Tools
- `openskills build` CLI command to compile skills to WASM
- Support multiple source languages: Rust (native), Python (Pyodide), JavaScript (QuickJS)
- Auto-generate skill.json manifests from source code
- Validate WASM modules against canonical interface (WIT)
- Migration guide for converting existing Python-based skills

### 3.3 – Local Mode (Developer Experience)
- Embedded web server (Axum/Actix) with hot reload
- File watcher for skill directory changes (auto-recompile on save)
- Developer-friendly logging, error messages, and debugging tools
- Drop-in replacement for Python service (same API, better performance)
- Single static binary distribution (no Python runtime required)

### 3.4 – Remote Mode (Production Deployments)
- TLS support for secure production deployments
- API key authentication and authorization
- Multi-source skill loading (filesystem, git repos, skill registry)
- Centralized audit logging and OpenTelemetry tracing
- docker-compose / Kubernetes helm charts
- Horizontal scaling support (stateless design)

### 3.5 – Backward Compatibility & Migration
- Python service continues to work (deprecated but supported through Phase 4)
- Dual-mode deployments (Python + WASM side-by-side)
- Gradual migration path for existing skills
- SDK wrappers remain unchanged (API contract preserved)

## Phase 4 – Multi-provider coverage
- Provide samples for LiteLLM, Ollama, vLLM, and other OpenAI-compatible gateways.
- Integrate safety policy hooks (allow/deny lists, cost ceilings, audit logs) with real configs.
- Support direct Claude Agent SDK compatibility by reusing the same skill bundles.

## Phase 5 – Developer experience
- VS Code extension for editing skills with schema-aware autocomplete.
- CLI (`openskills`) to lint, package, and publish skills (local + registry modes).
- Observability integration (OpenTelemetry spans per skill call, structured logs).

## Phase 6 – Advanced orchestration
- Streaming tool events + incremental script outputs.
- Workflow/backfill skills with queue + callback patterns.
- Shared skill registry + signing (to verify trusted publishers).

## Phase 7 – Community & governance
- Contribution guidelines, issue templates, architecture decision records.
- Example gallery (retrieval, code review, deployment automation).
- Publish benchmarks comparing response quality with/without skills.
