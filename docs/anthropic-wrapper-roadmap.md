# Anthropic SDK Wrapper - Implementation Roadmap

This roadmap details the implementation plan for the `anthropic-openskills` Python package, which provides OpenSkills integration for the official Anthropic Python SDK.

## Overview

**Goal**: Create a drop-in replacement for `anthropic.Anthropic` that automatically injects OpenSkills as native Claude tools.

**Timeline**: 6-8 weeks (parallelizable with Phase 3 WASM runtime)

**Dependencies**:
- ✅ Phase 1-2: Local Skills Service (Python) must be running
- ⏳ Phase 3: WASM runtime (parallel development, not blocking)

## Phase A1: Core Client Foundation (Week 1-2)

### A1.1 - Project Scaffolding
**Duration**: 2 days

**Tasks**:
- [ ] Create `anthropic-openskills` package structure
- [ ] Set up `pyproject.toml` with dependencies
  - `anthropic >= 0.40.0` (official SDK)
  - `httpx >= 0.27.0` (for Skills Service client)
  - `pydantic >= 2.0.0` (type validation)
- [ ] Configure development tooling
  - `pytest` for testing
  - `mypy` for type checking
  - `ruff` for linting
  - `black` for formatting
- [ ] Set up CI/CD pipeline (GitHub Actions)
  - Unit tests
  - Type checking
  - Linting
  - Integration tests (optional, manual trigger)
- [ ] Create basic documentation structure

**Deliverables**:
- Working Python package skeleton
- CI/CD pipeline passing
- Initial README with installation instructions

---

### A1.2 - Skills Service Client
**Duration**: 3 days

**Tasks**:
- [ ] Implement `SkillsServiceClient` base class
  ```python
  class SkillsServiceClient:
      def __init__(self, service_url: str, timeout: int = 30):
          self._service_url = service_url
          self._http = httpx.Client(timeout=timeout)

      def list_skills(self) -> list[SkillMetadata]:
          """GET /v1/skills"""

      def execute_skill(
          self, skill_name: str, arguments: dict
      ) -> SkillResult:
          """POST /v1/skills/execute"""

      def get_content(
          self, skill_name: str, path: str
      ) -> str:
          """GET /v1/skills/content"""
  ```
- [ ] Add caching layer for skill catalog
  - Configurable TTL (default 5 minutes)
  - Manual refresh API
  - Thread-safe cache access
- [ ] Implement retry logic with exponential backoff
- [ ] Add timeout handling and connection pooling
- [ ] Create `AsyncSkillsServiceClient` for async support
- [ ] Write comprehensive unit tests (mock HTTP responses)

**Deliverables**:
- `_skills_client.py` module with sync/async clients
- 90%+ test coverage
- Type hints for all public APIs

---

### A1.3 - Type Definitions
**Duration**: 2 days

**Tasks**:
- [ ] Define `SkillMetadata` model
  ```python
  class SkillMetadata(BaseModel):
      name: str
      description: str
      input_schema: dict[str, Any]
      output_schema: dict[str, Any] | None = None

      def to_tool_param(self) -> ToolParam:
          """Convert to Anthropic tool format"""
          return {
              "name": self.name,
              "description": self.description,
              "input_schema": self.input_schema,
          }
  ```
- [ ] Define `SkillResult` model
  ```python
  class SkillResult(BaseModel):
      status: Literal["ok", "error"]
      output: dict[str, Any] | None = None
      error: str | None = None
      metadata: dict[str, Any] = {}
  ```
- [ ] Define `SkillsConfig` model
  ```python
  class SkillsConfig(BaseModel):
      service_url: str = "http://localhost:8400"
      cache_ttl: int = 300
      timeout: int = 30
      retry_policy: RetryPolicy = RetryPolicy()
      enable_cache_control: bool = False
      telemetry: TelemetryConfig | None = None
  ```
- [ ] Create custom exception hierarchy
  ```python
  class SkillError(Exception):
      """Base exception for skill-related errors"""

  class SkillExecutionError(SkillError):
      """Skill execution failed"""
      def __init__(self, skill_name: str, error: str, logs: list[str]):
          self.skill_name = skill_name
          self.error = error
          self.logs = logs

  class SkillServiceUnavailable(SkillError):
      """Skills Service is unreachable"""
  ```

**Deliverables**:
- `types.py` with all data models
- `errors.py` with exception hierarchy
- Full type coverage for mypy strict mode

---

## Phase A2: Client Extension (Week 3)

### A2.1 - Extended Anthropic Client
**Duration**: 3 days

**Tasks**:
- [ ] Implement `Anthropic` client that extends `anthropic.Anthropic`
  ```python
  from anthropic import Anthropic as AnthropicBase

  class Anthropic(AnthropicBase):
      def __init__(
          self,
          *,
          api_key: str | None = None,
          # All standard Anthropic params...
          skills_service_url: str = "http://localhost:8400",
          auto_inject_skills: bool = True,
          skill_allow_list: list[str] | None = None,
          skill_deny_list: list[str] | None = None,
          skills_config: SkillsConfig | None = None,
          **kwargs,
      ):
          super().__init__(api_key=api_key, **kwargs)

          # Initialize skills client
          self._skills_client = SkillsServiceClient(
              service_url=skills_service_url,
              # ... config from skills_config
          )

          self._auto_inject_skills = auto_inject_skills
          self._skill_allow_list = skill_allow_list
          self._skill_deny_list = skill_deny_list
  ```
- [ ] Override `messages` property to return extended resource
- [ ] Add `skills` property for direct skills API access
- [ ] Implement skill filtering logic (allow/deny lists)
- [ ] Add connection validation on init (optional ping to Skills Service)
- [ ] Create `AsyncAnthropic` equivalent

**Deliverables**:
- `_client.py` with extended clients
- Backward compatibility tests (ensure standard Anthropic usage still works)

---

### A2.2 - Extended Messages Resource
**Duration**: 4 days

**Tasks**:
- [ ] Implement `Messages` resource extending `anthropic.resources.Messages`
  ```python
  from anthropic.resources.messages import Messages as MessagesBase

  class Messages(MessagesBase):
      def __init__(self, client: "Anthropic"):
          super().__init__(client)
          self._skills_client = client._skills_client
          self._auto_inject = client._auto_inject_skills

      def create(
          self,
          *,
          model: str,
          max_tokens: int,
          messages: list[MessageParam],
          tools: list[ToolParam] | NotGiven = NOT_GIVEN,
          # All other standard params...
          skills: list[str] | None = None,  # OpenSkills extension
          execute_tools: bool = False,       # OpenSkills extension
          **kwargs,
      ) -> Message:
          # 1. Inject skills if auto_inject enabled
          # 2. Call upstream create()
          # 3. If execute_tools=True, handle tool loop
          # 4. Return final response
  ```
- [ ] Implement skill injection logic
  - Fetch catalog from Skills Service (cached)
  - Filter by allow/deny lists
  - Merge with user-provided tools
  - Handle `skills` parameter override
- [ ] Implement tool execution loop (for `execute_tools=True`)
  - Detect `stop_reason == "tool_use"`
  - Execute each tool via Skills Service
  - Format tool results
  - Continue conversation automatically
  - Handle max iterations limit
- [ ] Add error handling for skill failures
  - Retry transient errors
  - Format errors as tool_result with is_error=True
  - Log skill execution details
- [ ] Support streaming mode (defer tool execution to caller)

**Deliverables**:
- `_messages.py` with extended Messages resource
- Async version (`AsyncMessages`)
- Comprehensive tests covering all paths

---

## Phase A3: Advanced Features (Week 4)

### A3.1 - Tool Execution Helpers
**Duration**: 2 days

**Tasks**:
- [ ] Add `SkillsResource` for direct skill access
  ```python
  class SkillsResource:
      def list(self) -> list[SkillMetadata]:
          """Fetch available skills"""

      def execute(
          self,
          skill_name: str,
          arguments: dict[str, Any],
          *,
          trace_id: str | None = None,
      ) -> dict[str, Any]:
          """Execute skill directly, return output dict"""

      def get_content(
          self, skill_name: str, path: str = "SKILL.md"
      ) -> str:
          """Fetch skill instructions"""

      def refresh_catalog(self) -> None:
          """Force refresh skill catalog cache"""
  ```
- [ ] Implement tool result formatting helpers
  - Convert SkillResult → ToolResultBlockParam
  - Handle errors vs success cases
  - Support multi-block content (text + images)
- [ ] Add convenience methods for common patterns
  ```python
  def execute_tool_use_block(
      self, tool_use: ToolUseBlock
  ) -> ToolResultBlockParam:
      """Execute a tool_use block and return formatted result"""
  ```

**Deliverables**:
- `_skills_resource.py` module
- Helper utilities in `_utils.py`

---

### A3.2 - Prompt Caching Support
**Duration**: 2 days

**Tasks**:
- [ ] Add `cache_control` to tool definitions when enabled
  ```python
  if skills_config.enable_cache_control:
      tool["cache_control"] = {"type": "ephemeral"}
  ```
- [ ] Make caching strategy configurable
  - `none`: No caching
  - `ephemeral`: Use ephemeral cache control
  - `auto`: Automatically enable for catalogs with 3+ skills
- [ ] Document caching benefits and cost implications
- [ ] Add tests verifying cache_control injection

**Deliverables**:
- Caching support in skill injection
- Documentation on when to use caching

---

### A3.3 - Progressive Disclosure
**Duration**: 3 days

**Tasks**:
- [ ] Implement lazy loading of SKILL.md on first tool use
  ```python
  # On first invocation of a skill:
  skill_result = skills_client.execute_skill(
      skill_name=tool_use.name,
      arguments=tool_use.input,
      include_instructions=True  # Fetch SKILL.md
  )

  # Response includes instructions
  {
      "status": "ok",
      "output": {...},
      "metadata": {
          "instructions": "# Skill Instructions\n...",
          "resources_loaded": ["reference/guide.md"]
      }
  }
  ```
- [ ] Add instruction caching (per-skill, in-memory)
- [ ] Optionally inject instructions as system message
  ```python
  # Before continuing with tool result
  if skill_instructions:
      messages.insert(0, {
          "role": "system",
          "content": f"Skill documentation:\n\n{skill_instructions}"
      })
  ```
- [ ] Make progressive disclosure configurable
  - `disabled`: Never load instructions
  - `on_first_use`: Load on first invocation (default)
  - `eager`: Load all instructions upfront

**Deliverables**:
- Progressive disclosure implementation
- Configuration options
- Tests for all modes

---

## Phase A4: Observability & Production Readiness (Week 5)

### A4.1 - Telemetry Integration
**Duration**: 3 days

**Tasks**:
- [ ] Add OpenTelemetry instrumentation
  ```python
  from opentelemetry import trace

  tracer = trace.get_tracer("anthropic_openskills")

  with tracer.start_as_current_span("skills.inject") as span:
      skills = skills_client.list_skills()
      span.set_attribute("skills.count", len(skills))
      span.set_attribute("skills.names", [s.name for s in skills])
  ```
- [ ] Instrument key operations:
  - Skill catalog fetch
  - Each skill execution
  - Tool result formatting
  - Error cases
- [ ] Add structured logging
  ```python
  import structlog

  logger = structlog.get_logger()
  logger.info("skill_executed", skill_name=name, duration_ms=123)
  ```
- [ ] Make telemetry optional (disabled by default)
  ```python
  skills_config = SkillsConfig(
      telemetry=TelemetryConfig(
          enabled=True,
          tracer=my_tracer,
          log_inputs=False,  # Privacy: don't log inputs
          log_outputs=True,
      )
  )
  ```

**Deliverables**:
- Full OpenTelemetry support
- Structured logging
- Privacy-aware configuration

---

### A4.2 - Error Handling & Resilience
**Duration**: 2 days

**Tasks**:
- [ ] Implement comprehensive error handling
  - Network timeouts → fallback to no skills
  - Skill execution errors → format as tool error
  - Invalid responses → log and skip
- [ ] Add circuit breaker pattern
  ```python
  class CircuitBreaker:
      """Stop calling Skills Service after N consecutive failures"""
      def __init__(self, threshold: int = 5, timeout: int = 60):
          self._failures = 0
          self._threshold = threshold
          self._open_until: float | None = None

      def call(self, fn: Callable) -> Any:
          if self.is_open():
              raise ServiceUnavailableError()
          try:
              result = fn()
              self._failures = 0
              return result
          except Exception:
              self._failures += 1
              if self._failures >= self._threshold:
                  self._open_until = time.time() + self._timeout
              raise
  ```
- [ ] Implement graceful degradation
  - If Skills Service down, continue without skills
  - Log warning but don't fail user requests
  - Optionally fail fast if `require_skills=True`
- [ ] Add health check endpoint
  ```python
  client.skills.health_check() -> HealthStatus
  ```

**Deliverables**:
- Resilient error handling
- Circuit breaker implementation
- Graceful degradation tests

---

### A4.3 - Security & Validation
**Duration**: 2 days

**Tasks**:
- [ ] Validate skill metadata from service
  - Ensure `name` matches regex `^[a-z][a-z0-9_.-]*$`
  - Validate `input_schema` is valid JSON Schema
  - Check for required fields
- [ ] Sanitize skill inputs/outputs
  - Prevent injection attacks
  - Validate types match schema
  - Size limits for inputs/outputs
- [ ] Add audit logging
  ```python
  audit_log.info(
      "skill_invoked",
      user_id=session.user_id,
      skill_name=skill_name,
      trace_id=trace_id,
      timestamp=datetime.utcnow().isoformat(),
  )
  ```
- [ ] Document security best practices
  - Use TLS for Skills Service in production
  - Implement API key authentication
  - Rate limiting recommendations

**Deliverables**:
- Input/output validation
- Audit logging support
- Security documentation

---

## Phase A5: Testing & Examples (Week 6)

### A5.1 - Comprehensive Test Suite
**Duration**: 4 days

**Tasks**:
- [ ] Unit tests (target: 90%+ coverage)
  - Skills Service client (mocked HTTP)
  - Skill injection logic
  - Tool execution flow
  - Error handling paths
  - Caching behavior
  - Filter logic (allow/deny lists)
- [ ] Integration tests (require running service)
  - End-to-end skill execution
  - Multi-turn conversations
  - Streaming mode
  - Progressive disclosure
  - Error recovery
- [ ] Performance tests
  - Skill injection overhead (<10ms)
  - Catalog caching effectiveness
  - Concurrent request handling
- [ ] Compatibility tests
  - Works with `anthropic>=0.40.0`
  - Backward compatibility (standard usage still works)
  - Python 3.9, 3.10, 3.11, 3.12

**Deliverables**:
- Full test suite
- CI/CD running all tests
- Coverage report >90%

---

### A5.2 - Example Applications
**Duration**: 3 days

**Tasks**:
- [ ] Create `examples/` directory with demos:
  - `basic_usage.py` - Simple skill invocation
  - `manual_tool_loop.py` - Manual tool execution loop
  - `auto_execution.py` - Using `execute_tools=True`
  - `streaming.py` - Streaming with skills
  - `beta_tool_runner.py` - Using beta tool runner
  - `progressive_disclosure.py` - Level 2/3 loading
  - `multi_skill.py` - Orchestrating multiple skills
- [ ] Add detailed comments and docstrings
- [ ] Ensure all examples are runnable
- [ ] Include setup instructions in each example
- [ ] Add README for examples directory

**Deliverables**:
- 7+ working examples
- Examples README
- Quick start guide

---

## Phase A6: Documentation & Release (Week 7-8)

### A6.1 - Documentation
**Duration**: 5 days

**Tasks**:
- [ ] Write comprehensive README
  - Installation
  - Quick start
  - Key features
  - Comparison with OpenAI wrapper
  - Link to full docs
- [ ] API reference documentation
  - Auto-generate from docstrings (Sphinx/mkdocs)
  - Type annotations visible
  - Examples for each method
- [ ] User guides
  - Getting started tutorial
  - Manual vs automatic tool execution
  - Streaming guide
  - Error handling best practices
  - Production deployment guide
  - Security considerations
- [ ] Migration guide
  - From standard Anthropic SDK
  - From OpenAI wrapper
- [ ] Contributing guide
  - Development setup
  - Running tests
  - Code style
  - PR process

**Deliverables**:
- Full documentation site (GitHub Pages or ReadTheDocs)
- API reference
- User guides
- Contributing guide

---

### A6.2 - Package Release
**Duration**: 2 days

**Tasks**:
- [ ] Finalize `pyproject.toml`
  - Correct version (start with `0.1.0`)
  - Complete metadata (authors, license, URLs)
  - Accurate dependencies
  - Correct classifiers
- [ ] Create `CHANGELOG.md`
- [ ] Write release notes
- [ ] Build and test package
  ```bash
  python -m build
  twine check dist/*
  ```
- [ ] Publish to PyPI
  ```bash
  twine upload dist/*
  ```
- [ ] Create GitHub release with notes
- [ ] Update main OpenSkills README to link to package

**Deliverables**:
- Published package on PyPI
- GitHub release v0.1.0
- Updated project documentation

---

### A6.3 - Integration with Main Project
**Duration**: 2 days

**Tasks**:
- [ ] Update main `openskills` README
  - Add Anthropic wrapper to package list
  - Update status table
- [ ] Update `docs/roadmap.md`
  - Mark Phase A as complete
  - Add any learnings
- [ ] Create demo video/GIF showing usage
- [ ] Announce release
  - Blog post
  - Social media
  - Relevant communities (Reddit, Discord, etc.)

**Deliverables**:
- Updated project documentation
- Release announcement
- Demo materials

---

## Phase A7: Advanced Integration (Future)

### A7.1 - Beta Tool Runner Deep Integration
**Status**: Future enhancement

**Tasks**:
- [ ] Extend `beta.messages.tool_runner` for seamless skill support
- [ ] Auto-execute skills in tool runner loop
- [ ] Add skill-specific retry logic
- [ ] Support skill composition (skills calling skills)

---

### A7.2 - Skill Marketplace Integration
**Status**: Future enhancement

**Tasks**:
- [ ] Support remote skill registries
- [ ] Implement skill signing/verification
- [ ] Add skill dependency resolution
- [ ] License enforcement integration

---

## Success Metrics

### Phase A1-A2 (Core)
- [ ] Client successfully extends official SDK
- [ ] Skills auto-inject into tool calls
- [ ] Tool execution loop works end-to-end
- [ ] 90%+ test coverage

### Phase A3-A4 (Advanced)
- [ ] Prompt caching reduces latency by 30%+
- [ ] Progressive disclosure works correctly
- [ ] Graceful degradation when service down
- [ ] Full observability integration

### Phase A5-A6 (Production)
- [ ] Package published to PyPI
- [ ] Documentation complete
- [ ] 5+ working examples
- [ ] Zero breaking changes to standard SDK usage

### Phase A7 (Future)
- [ ] Beta tool runner integration complete
- [ ] Marketplace support implemented

---

## Milestones

| Milestone | Target Date | Deliverables |
|-----------|-------------|--------------|
| **M1: Foundation** | Week 2 | Skills Service client, type system, basic tests |
| **M2: Core Wrapper** | Week 3 | Extended client, skill injection, tool execution |
| **M3: Features** | Week 4 | Caching, progressive disclosure, advanced features |
| **M4: Production** | Week 5 | Observability, security, error handling |
| **M5: Quality** | Week 6 | Tests, examples, documentation |
| **M6: Release** | Week 8 | PyPI package, release announcement |

---

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Anthropic SDK breaking changes | High | Pin to specific version range, monitor releases |
| Skills Service API changes | Medium | Version API, maintain backward compatibility |
| Performance overhead | Medium | Benchmark early, optimize caching, lazy loading |
| Complex async support | Medium | Leverage existing AsyncAnthropic patterns |
| Security vulnerabilities | High | Security review, input validation, audit logging |

---

## Dependencies

### Required
- ✅ Local Skills Service (Python) must be deployed and accessible
- ✅ Official Anthropic SDK version ≥0.40.0

### Optional
- ⏳ WASM Runtime (Phase 3) - provides better performance but not required
- ⏳ Skill Marketplace - enables remote skill loading

---

## Parallel Work Streams

The following can be developed in parallel:

1. **Core wrapper** (A1-A2) - Primary focus, blocking for everything else
2. **Advanced features** (A3) - Can start once A2 complete
3. **Observability** (A4.1) - Independent, can develop alongside A3
4. **Security** (A4.3) - Independent, can develop alongside A3
5. **Examples** (A5.2) - Can start once A2 complete
6. **Documentation** (A6.1) - Can progress throughout

**Suggested team allocation**:
- 2 engineers on core wrapper (A1-A2)
- 1 engineer on advanced features (A3)
- 1 engineer on observability + security (A4)
- 1 technical writer on documentation (A6.1)

---

## Post-Release Roadmap

### v0.2.0 - Enhanced Features
- Skill composition (skills calling skills)
- Advanced caching strategies
- Performance optimizations

### v0.3.0 - Marketplace Integration
- Remote skill registries
- Skill signing and verification
- License enforcement

### v1.0.0 - Production Stable
- Battle-tested in production
- Full feature parity with OpenAI wrapper
- Comprehensive documentation
- Guaranteed API stability

---

## Related Documents

- `docs/anthropic-wrapper.md` - Full architecture and API design
- `docs/local-service.md` - Skills Service API contract
- `docs/wasm-runtime-architecture.md` - Next-gen runtime (Phase 3)
- `docs/roadmap.md` - Overall project roadmap
