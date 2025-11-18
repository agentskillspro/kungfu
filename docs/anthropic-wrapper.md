# Anthropic SDK Wrapper for OpenSkills

This document describes the OpenSkills integration layer for the Anthropic Python SDK, enabling Skills to work seamlessly with Claude API through the official SDK.

## Overview

The Anthropic wrapper provides a drop-in replacement for the standard Anthropic client that automatically:
1. Discovers and loads OpenSkills from the Local Skills Service
2. Injects skills as native Anthropic tools in message requests
3. Routes tool invocations to the Skills Service for execution
4. Returns results back to Claude in the proper format
5. Supports both streaming and non-streaming modes
6. Integrates with the beta tool runner for automatic orchestration

**Key principle**: Since we're wrapping the **official Anthropic SDK** (not OpenAI), Claude natively understands all our tool definitions. We just need to handle discovery, routing, and execution.

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                  Your Application                       │
└───────────────────────┬─────────────────────────────────┘
                        │
                        │ from anthropic_openskills import Anthropic
                        │ client = Anthropic(skills_service_url=...)
                        │
                        ▼
┌─────────────────────────────────────────────────────────┐
│              AnthropicOpenSkills Client                 │
│  ┌─────────────────────────────────────────────────┐   │
│  │ 1. Intercept messages.create()                  │   │
│  │ 2. Fetch skill catalog from Skills Service      │   │
│  │ 3. Inject skills as tools[] parameter           │   │
│  │ 4. Call upstream Anthropic SDK                  │   │
│  └─────────────────────────────────────────────────┘   │
└───────────────────────┬─────────────────────────────────┘
                        │
         ┌──────────────┴──────────────┐
         │                             │
         ▼                             ▼
┌────────────────────┐     ┌──────────────────────────┐
│  Anthropic API     │     │  Local Skills Service    │
│  (Claude)          │     │  (REST API)              │
│                    │     │                          │
│  Receives tools,   │     │  - GET /v1/skills        │
│  returns tool_use  │     │  - POST /v1/skills/execute│
└────────────────────┘     │  - GET /v1/skills/content│
         │                 └──────────────────────────┘
         │                             ▲
         │  ToolUseBlock               │
         │  (skill invocation)         │
         │                             │
         └─────────────────────────────┘
                        │
                        ▼
             Execute skill, return result
```

## Core Wrapper Design

### Client Initialization

```python
from anthropic_openskills import Anthropic

# Standard usage
client = Anthropic(
    api_key="sk-ant-...",  # Standard Anthropic args
    skills_service_url="http://localhost:8400",  # OpenSkills-specific
    auto_inject_skills=True,  # Automatically inject available skills
    skill_allow_list=None,  # Optional: whitelist specific skills
    skill_deny_list=None,   # Optional: blacklist specific skills
)

# Advanced usage with custom skills config
client = Anthropic(
    skills_config={
        "service_url": "http://localhost:8400",
        "cache_ttl": 300,  # Cache skill catalog for 5 minutes
        "timeout": 30,
        "retry_policy": {"max_attempts": 3, "backoff": "exponential"},
    }
)
```

### Messages API Integration

The wrapper extends the standard `Messages` resource to inject skills:

```python
# User code - looks identical to standard Anthropic SDK
response = client.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Search my codebase for authentication logic"}],
)

# Behind the scenes:
# 1. Wrapper calls Skills Service: GET /v1/skills
# 2. Converts skill metadata to Anthropic tool format
# 3. Injects into tools=[] parameter
# 4. Calls upstream client.messages.create(tools=[...], ...)
# 5. If response has tool_use, routes to Skills Service
# 6. Returns final response
```

### Tool Injection Logic

```python
# Skills Service response (GET /v1/skills)
[
  {
    "name": "repo.search",
    "description": "Searches source files for code patterns",
    "input_schema": {
      "type": "object",
      "properties": {
        "query": {"type": "string", "description": "Search query"},
        "file_pattern": {"type": "string", "description": "File glob pattern"}
      },
      "required": ["query"]
    }
  }
]

# Converted to Anthropic tool format
tools = [
  {
    "name": "repo.search",
    "description": "Searches source files for code patterns",
    "input_schema": {
      "type": "object",
      "properties": {
        "query": {"type": "string", "description": "Search query"},
        "file_pattern": {"type": "string", "description": "File glob pattern"}
      },
      "required": ["query"]
    }
  }
]

# Passed to Anthropic SDK (native format, no translation needed!)
response = anthropic_client.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[...],
    tools=tools,  # <-- Injected here
)
```

### Tool Execution Flow

```python
# Claude returns a message with tool_use
response = client.messages.create(...)

# Response structure
{
  "id": "msg_abc123",
  "role": "assistant",
  "content": [
    {"type": "text", "text": "I'll search for authentication logic."},
    {
      "type": "tool_use",
      "id": "toolu_xyz789",
      "name": "repo.search",
      "input": {"query": "authentication", "file_pattern": "**/*.py"}
    }
  ],
  "stop_reason": "tool_use"
}

# Wrapper detects stop_reason == "tool_use"
# For each tool_use block:
tool_use = response.content[1]

# Execute via Skills Service
skill_result = requests.post(
    f"{skills_service_url}/v1/skills/execute",
    json={
        "skill_name": tool_use.name,
        "arguments": tool_use.input,
        "session": {"trace_id": response.id}
    }
).json()

# Convert to tool_result format
tool_result_message = {
    "role": "user",
    "content": [
        {
            "type": "tool_result",
            "tool_use_id": tool_use.id,
            "content": json.dumps(skill_result["output"])
        }
    ]
}

# Continue conversation with tool result
final_response = client.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[
        original_user_message,
        {"role": "assistant", "content": response.content},
        tool_result_message
    ],
    tools=tools
)
```

## Integration Patterns

### Pattern 1: Transparent Auto-Injection (Recommended)

```python
# Skills are automatically available to Claude
client = Anthropic(api_key="...", skills_service_url="http://localhost:8400")

response = client.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Analyze the PDF at /path/to/doc.pdf"}],
)

# Claude can use any skill from the catalog without explicit declaration
```

### Pattern 2: Explicit Skill Selection

```python
# Only inject specific skills
client = Anthropic(
    api_key="...",
    skills_service_url="http://localhost:8400",
    skill_allow_list=["pdf.extract", "pdf.analyze"]
)

response = client.messages.create(...)
# Only pdf.extract and pdf.analyze are available
```

### Pattern 3: Manual Tool Loop

```python
# For fine-grained control
client = Anthropic(api_key="...", skills_service_url="http://localhost:8400")

messages = [{"role": "user", "content": "What's the weather in SF?"}]

while True:
    response = client.messages.create(
        model="claude-sonnet-4-5-20250929",
        max_tokens=1024,
        messages=messages
    )

    if response.stop_reason != "tool_use":
        break

    # Append assistant message
    messages.append({"role": "assistant", "content": response.content})

    # Execute tools
    tool_results = []
    for block in response.content:
        if block.type == "tool_use":
            result = client.skills.execute(block.name, block.input)
            tool_results.append({
                "type": "tool_result",
                "tool_use_id": block.id,
                "content": json.dumps(result)
            })

    # Append tool results
    messages.append({"role": "user", "content": tool_results})

print(response.content[0].text)
```

### Pattern 4: Beta Tool Runner Integration

```python
from anthropic_openskills import Anthropic

client = Anthropic(api_key="...", skills_service_url="http://localhost:8400")

# Use beta tool runner for automatic orchestration
runner = client.beta.messages.tool_runner(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Search for API endpoints"}],
    # Skills are automatically injected
)

# Tool loop handled automatically
for message in runner:
    print(message)

final_response = runner.final_message
```

### Pattern 5: Streaming with Skills

```python
# Streaming mode with automatic skill injection
async with client.messages.stream(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Analyze this document"}],
) as stream:
    async for event in stream:
        if event.type == "content_block_start" and event.content_block.type == "tool_use":
            print(f"Starting tool: {event.content_block.name}")
        elif event.type == "content_block_delta":
            if hasattr(event.delta, "partial_json"):
                print(f"Tool input: {event.delta.partial_json}")

    message = await stream.get_final_message()

    # Handle tool execution if needed
    if message.stop_reason == "tool_use":
        # Execute tools via skills service
        ...
```

## Skill Metadata Translation

OpenSkills metadata already matches Anthropic's tool format perfectly:

| OpenSkills Field | Anthropic Tool Field | Notes |
|------------------|---------------------|--------|
| `name` | `name` | Direct mapping |
| `description` | `description` | Direct mapping |
| `input_schema` | `input_schema` | Both use JSON Schema |
| N/A | `cache_control` | Optional prompt caching (added by wrapper if configured) |

**No translation needed** - OpenSkills skill definitions are already Anthropic-native!

## Advanced Features

### Prompt Caching for Skills

Enable prompt caching to reduce latency for repeated skill calls:

```python
client = Anthropic(
    api_key="...",
    skills_service_url="http://localhost:8400",
    skills_config={
        "enable_cache_control": True,  # Add cache_control to tool definitions
        "cache_breakpoint": "ephemeral"
    }
)

# Tools are injected with cache_control
tools = [
    {
        "name": "repo.search",
        "description": "...",
        "input_schema": {...},
        "cache_control": {"type": "ephemeral"}  # <-- Added by wrapper
    }
]
```

### Progressive Disclosure Integration

Handle Level 2 (instructions) and Level 3 (resources) loading:

```python
# When skill is first invoked, optionally load SKILL.md
skill_result = requests.post(
    f"{skills_service_url}/v1/skills/execute",
    json={
        "skill_name": "pdf.extract",
        "arguments": {"path": "/doc.pdf"},
        "include_instructions": True  # Fetch SKILL.md if not cached
    }
)

# Response includes both result and instructions
{
    "status": "ok",
    "output": {"text": "Extracted content..."},
    "metadata": {
        "instructions": "# PDF Extraction\n\nThis skill extracts...",
        "resources_loaded": ["reference/formats.md"]
    }
}
```

### Error Handling

```python
try:
    response = client.messages.create(...)
except SkillExecutionError as e:
    # Skill failed to execute
    print(f"Skill {e.skill_name} failed: {e.error}")
    print(f"Logs: {e.logs}")
except SkillServiceUnavailable as e:
    # Skills Service is down - fallback to no skills
    response = client.messages.create(tools=None, ...)
```

### Observability

```python
# Enable telemetry
client = Anthropic(
    api_key="...",
    skills_service_url="http://localhost:8400",
    skills_config={
        "telemetry": {
            "enabled": True,
            "tracer": opentelemetry_tracer,
            "log_skill_inputs": True,
            "log_skill_outputs": True,
        }
    }
)

# Emits spans for:
# - Skill catalog fetch
# - Each skill execution
# - Tool result formatting
```

## API Surface

### `Anthropic` Client

```python
class Anthropic(anthropic.Anthropic):
    def __init__(
        self,
        *,
        api_key: str | None = None,
        # ... all standard Anthropic params ...

        # OpenSkills-specific params
        skills_service_url: str = "http://localhost:8400",
        auto_inject_skills: bool = True,
        skill_allow_list: list[str] | None = None,
        skill_deny_list: list[str] | None = None,
        skills_config: SkillsConfig | None = None,
    ) -> None:
        ...

    @property
    def skills(self) -> SkillsResource:
        """Access to skills management API"""
        ...
```

### `SkillsResource`

```python
class SkillsResource:
    def list(self) -> list[SkillMetadata]:
        """Fetch available skills from service"""
        ...

    def execute(
        self,
        skill_name: str,
        arguments: dict[str, Any],
        *,
        trace_id: str | None = None,
    ) -> dict[str, Any]:
        """Execute a skill directly"""
        ...

    def get_content(
        self,
        skill_name: str,
        path: str = "SKILL.md"
    ) -> str:
        """Fetch skill instructions/resources"""
        ...

    def refresh_catalog(self) -> None:
        """Force refresh skill catalog"""
        ...
```

### `MessagesResource` (Extended)

```python
class Messages(anthropic.resources.Messages):
    def create(
        self,
        *,
        # ... all standard Anthropic params ...

        # OpenSkills extensions (optional)
        skills: list[str] | None = None,  # Override auto-injection
        execute_tools: bool = False,  # Auto-execute tool calls (single turn)
    ) -> Message:
        """
        Create message with automatic skill injection.

        If execute_tools=True, automatically handles tool execution loop
        and returns final message (convenience for single-turn interactions).
        """
        ...
```

## Comparison: Anthropic vs OpenAI Wrapper

| Feature | Anthropic Wrapper | OpenAI Wrapper |
|---------|-------------------|----------------|
| **Native tool format** | ✅ Yes (skills = tools) | ❌ No (translation needed) |
| **Streaming support** | ✅ Native SSE | ✅ Via OpenAI streaming |
| **Tool execution loop** | ✅ Beta tool runner | ❌ Manual only |
| **Prompt caching** | ✅ cache_control support | ❌ Not applicable |
| **Provider** | Anthropic Claude only | OpenAI + compatible APIs |
| **Complexity** | Lower (native mapping) | Higher (format translation) |
| **Use case** | Claude API users | OpenAI/OSS model users |

**Key insight**: The Anthropic wrapper is **simpler** because Anthropic's tool format and OpenSkills skill format are identical. No translation layer needed!

## Implementation Notes

### Inheritance Strategy

```python
# Extend official SDK classes
from anthropic import Anthropic as AnthropicBase
from anthropic.resources.messages import Messages as MessagesBase

class Messages(MessagesBase):
    def __init__(self, client: "Anthropic") -> None:
        super().__init__(client)
        self._skills_client = client._skills_client

    def create(self, **kwargs) -> Message:
        # Inject skills if not explicitly provided
        if "tools" not in kwargs and self._client._auto_inject_skills:
            skills = self._skills_client.list()
            kwargs["tools"] = [skill.to_tool_param() for skill in skills]

        # Call upstream
        return super().create(**kwargs)

class Anthropic(AnthropicBase):
    def __init__(self, *, skills_service_url: str = ..., **kwargs):
        super().__init__(**kwargs)
        self._skills_client = SkillsServiceClient(skills_service_url)
        self._messages = Messages(self)  # Override with our class

    @property
    def messages(self) -> Messages:
        return self._messages
```

### Caching Strategy

```python
class SkillsServiceClient:
    def __init__(self, service_url: str, cache_ttl: int = 300):
        self._service_url = service_url
        self._cache_ttl = cache_ttl
        self._catalog_cache: tuple[float, list[SkillMetadata]] | None = None

    def list(self, force_refresh: bool = False) -> list[SkillMetadata]:
        now = time.time()

        # Return cached if valid
        if not force_refresh and self._catalog_cache:
            timestamp, skills = self._catalog_cache
            if now - timestamp < self._cache_ttl:
                return skills

        # Fetch fresh
        response = requests.get(f"{self._service_url}/v1/skills")
        skills = [SkillMetadata(**s) for s in response.json()]
        self._catalog_cache = (now, skills)
        return skills
```

### Async Support

```python
from anthropic import AsyncAnthropic as AsyncAnthropicBase

class AsyncAnthropic(AsyncAnthropicBase):
    def __init__(self, *, skills_service_url: str = ..., **kwargs):
        super().__init__(**kwargs)
        self._skills_client = AsyncSkillsServiceClient(skills_service_url)

    # Same pattern as sync version
```

## Example: Complete Multi-Turn Conversation

```python
from anthropic_openskills import Anthropic

client = Anthropic(
    api_key="sk-ant-...",
    skills_service_url="http://localhost:8400"
)

messages = [
    {"role": "user", "content": "Find all TODO comments in my Python files"}
]

while True:
    response = client.messages.create(
        model="claude-sonnet-4-5-20250929",
        max_tokens=2048,
        messages=messages
    )

    # Add assistant response
    messages.append({"role": "assistant", "content": response.content})

    # Check if done
    if response.stop_reason == "end_turn":
        break

    # Handle tool use
    if response.stop_reason == "tool_use":
        tool_results = []

        for block in response.content:
            if block.type == "tool_use":
                print(f"Executing skill: {block.name}")

                # Execute via skills client
                result = client.skills.execute(
                    skill_name=block.name,
                    arguments=block.input
                )

                tool_results.append({
                    "type": "tool_result",
                    "tool_use_id": block.id,
                    "content": json.dumps(result)
                })

        # Add tool results
        messages.append({"role": "user", "content": tool_results})
        continue

    # Handle other stop reasons
    break

# Extract final text
final_text = "".join(
    block.text for block in response.content if block.type == "text"
)
print(final_text)
```

## Testing

### Unit Tests

```python
# Mock Skills Service
@pytest.fixture
def mock_skills_service():
    with responses.RequestsMock() as rsps:
        rsps.add(
            responses.GET,
            "http://localhost:8400/v1/skills",
            json=[{
                "name": "test.skill",
                "description": "Test skill",
                "input_schema": {"type": "object", "properties": {}}
            }]
        )
        yield rsps

def test_skill_injection(mock_skills_service):
    client = Anthropic(
        api_key="test",
        skills_service_url="http://localhost:8400"
    )

    # Should inject skills automatically
    with patch.object(client._http_client, "send") as mock_send:
        client.messages.create(
            model="claude-3-sonnet-20240229",
            max_tokens=100,
            messages=[{"role": "user", "content": "Hello"}]
        )

        # Check tools were injected
        request = mock_send.call_args[0][0]
        body = json.loads(request.content)
        assert "tools" in body
        assert body["tools"][0]["name"] == "test.skill"
```

### Integration Tests

```python
@pytest.mark.integration
def test_end_to_end_skill_execution():
    # Requires running Skills Service
    client = Anthropic(
        api_key=os.environ["ANTHROPIC_API_KEY"],
        skills_service_url="http://localhost:8400"
    )

    response = client.messages.create(
        model="claude-sonnet-4-5-20250929",
        max_tokens=1024,
        messages=[{"role": "user", "content": "Use the demo skill"}]
    )

    assert response.stop_reason == "tool_use"
    tool_use = next(b for b in response.content if b.type == "tool_use")

    result = client.skills.execute(tool_use.name, tool_use.input)
    assert result["status"] == "ok"
```

## Distribution

Package structure:

```
anthropic-openskills/
├── pyproject.toml
├── README.md
├── src/
│   └── anthropic_openskills/
│       ├── __init__.py
│       ├── _client.py           # Extended Anthropic client
│       ├── _messages.py         # Extended Messages resource
│       ├── _skills_client.py    # Skills Service HTTP client
│       ├── types.py             # Type definitions
│       └── errors.py            # Custom exceptions
├── tests/
│   ├── unit/
│   └── integration/
└── examples/
    ├── basic_usage.py
    ├── tool_runner.py
    └── streaming.py
```

Install:
```bash
pip install anthropic-openskills
```

Dependencies:
```toml
[project]
name = "anthropic-openskills"
dependencies = [
    "anthropic>=0.40.0",  # Official SDK
    "httpx>=0.27.0",      # Already a dep of anthropic
    "pydantic>=2.0.0",    # Already a dep of anthropic
]
```

## Next Steps

See `docs/anthropic-wrapper-roadmap.md` for detailed implementation plan.
