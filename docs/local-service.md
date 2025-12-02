# Local Skills Service

Because OpenAI does not expose Claude's Skills API, we run a local service that plays the same role. This document defines the API surface and deployment considerations.

> **Note:** This document describes the REST API contract that both the **Python service** (Phase 1-2) and **Rust WASM runtime** (Phase 3+) implement. For the next-generation WASM architecture, see [`wasm-runtime-architecture.md`](./wasm-runtime-architecture.md).

## Overview

- **Protocol**: REST (JSON) to keep the bootstrap simple. Future work may add gRPC for streaming logs.
- **Port**: `8400` by default.
- **Responsibilities**:
  1. Host the skill catalog (hot reload from disk or remote registry) and expose Level-1 metadata (frontmatter `name`/`description`).
  2. Stream Level-2 instructions (`SKILL.md` body) and Level-3 resources (linked markdown, scripts, assets) on demand so the wrapper can mimic Claude's progressive disclosure flow.
  3. Execute skills in various runtimes (shell, HTTP proxy, serverless, container) and surface deterministic outputs/logs.
  4. Validate inputs/outputs against JSON Schema.
  5. Emit structured telemetry for audits.

## Filesystem emulation

Anthropic's Skills execute inside a VM where Claude shells into `SKILL.md`, `FORMS.md`, or bundled scripts. OpenAI runtimes lack that VM, so the Local Skills Service exposes equivalent primitives:

- **Mount skills**: Each skill directory is mounted/read-only under the service (e.g., `/var/openskills/skills/pdf-processing`).
- **Read files**: `GET /v1/skills/content?skill=pdf-processing&path=SKILL.md` returns the markdown body. The wrapper turns this into a tool response, simulating `bash: cat pdf-processing/SKILL.md`.
- **Run scripts**: `POST /v1/skills/execute-script` executes files under `scripts/` with arguments/environment defined in the skill manifest. Outputs/exit codes stream back to the model without revealing the entire script code.
- **Reference registry**: Because references should stay one hop from `SKILL.md`, the service enforces relative-path access and blocks climbing outside the skill root.

## API

### `GET /v1/skills`
Returns the skills visible to the caller.

Example:
```json
[
  {
    "name": "repo.search",
    "description": "Searches source files",
    "input_schema": { "type": "object", "properties": {"query": {"type": "string"}} },
    "output_schema": { "type": "object", "properties": {"results": {"type": "array"}} }
  }
]
```

### `POST /v1/skills/execute`
Executes a skill.

This endpoint relies on a per-skill `skill.json` manifest that specifies how to run the default action:

```json
{
  "version": 1,
  "execution": {
    "type": "process",
    "command": ["python3", "scripts/task.py"],
    "timeout_ms": 30000,
    "env": {"REQUEST_TIMEOUT": "30"}
  }
}
```

Request body:
```json
{
  "skill_name": "repo.search",
  "arguments": {"query": "cache invalidation"},
  "session": {
    "conversation_id": "abc123",
    "user_id": "u-42",
    "trace_id": "a1b2"
  }
}
```

Response body:
```json
{
  "status": "ok",
  "output": {
    "results": [
      {"path": "src/cache.ts", "line": 218, "snippet": "..."}
    ]
  },
  "stdout": "{\"results\":[...]}",
  "stderr": "",
  "exit_code": 0,
  "duration_ms": 523,
  "metadata": {
    "duration_ms": 523
  }
}
```

The registry validates `arguments` and parsed stdout against each skill’s JSON Schemas. Invalid payloads return `400` responses so wrappers can ask the model to retry with corrected parameters.

### `GET /v1/skills/content`
Streams a file from a skill package to replicate Claude's `bash: cat ...` behavior.

Query parameters:

| Name | Description |
|------|-------------|
| `skill` | Skill identifier (`name` from frontmatter) |
| `path` | Relative path inside the skill directory (e.g., `SKILL.md`, `reference/forms.md`) |
| `range` *(optional)* | Byte range encoded as `start:end` to mimic `head`/`tail` |

Response body:
```json
{
  "path": "SKILL.md",
  "content": "# ...",
  "size": 4096,
  "range": {"start": 0, "end": 2048},
  "checksum": "ab12cd..."
}
```

Checksums help wrappers verify integrity when streaming large files in chunks.

### `POST /v1/skills/execute-script`
Runs a script from the `scripts/` subdirectory with structured parameters.

Request body:

```json
{
  "skill_name": "pdf-processing",
  "script": "scripts/fill_form.py",
  "argv": ["input.pdf", "fields.json", "output.pdf"],
  "env": {"REQUEST_TIMEOUT": "30"},
  "stdin": ""
}
```

Response:

```json
{
  "status": "ok",
  "stdout": "Filled 12 fields",
  "stderr": "",
  "exit_code": 0,
  "duration_ms": 412
}
```

### `POST /v1/skills/validate`
Optional endpoint to validate new skills before publishing. Accepts the raw skill JSON/YAML and returns lint findings.

## Execution backends

The service supports pluggable executors:

- **HTTP proxy** – Forward request to a remote webhook.
- **Local process** – Execute a binary or script with serialized JSON arguments.
- **Container job** – Launch a container per invocation for isolation.
- **Workflow trigger** – Publish to a queue or orchestrator, return job status.

Each executor must conform to a simple interface:

```ts
interface SkillExecutor {
  canHandle(skill: SkillDefinition): boolean;
  execute(input: SkillInvocation): Promise<SkillResult>;
}
```

## Security & policy

- Skills declare required secrets via `execution.env`. The service pulls values from `vault`, `.env`, or OS keychains.
- Use per-skill allow lists so only approved teams can load sensitive skills.
- Implement resource limits (CPU, memory, execution time) per skill.

## Local development loop

1. Run `npm run dev:skills-service` (planned script) – starts the service with auto-reload.
2. Update a skill YAML; the service detects changes and revalidates.
3. Use the OpenSkills wrapper in your app. When a tool call fires, inspect service logs to debug.

## Deployment

- Container image published to GHCR (planned).
- Helm chart / Docker Compose for staging clusters.
- Optional integration with queue-based execution for long-running skills.

## Extending beyond OpenAI

Because the service is provider-agnostic, any model that can emit tool calls can leverage the same infrastructure (Anthropic, Mistral, local LLMs). Only the thin client wrapper changes per provider.

## Runtime constraints

Skill packages may assume different execution capabilities per surface (Claude API vs Claude Code vs OpenAI). Capture those assumptions in the skill manifest so the service can enforce them:

- `execution.network_access`: `none | outbound | host` – default `none` to mirror Claude API.
- `execution.packages`: list of dependencies that must be installed in the service sandbox before scripts run.
- `execution.resource_limits`: CPU, memory, and wall-clock quotas.

When the service detects a mismatch (e.g., a skill that requests outbound network while the tenant forbids it), it returns a structured error so the wrapper can tell the model to fall back gracefully.
