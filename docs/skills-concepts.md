# Skills Concepts

This document summarizes how Claude Skills behave today and how the OpenSkills wrapper mirrors the same semantics for OpenAI-compatible runtimes.

## 1. Skill definition schema & filesystem layout

Claude Skills are defined as JSON objects with at least the following fields, but every published skill also lives on disk as a directory containing `SKILL.md`, optional reference markdown, and scripts/resources that execute in Claude's VM:

| Field | Purpose | OpenSkills equivalent |
|-------|---------|-----------------------|
| `name` | Unique identifier for the skill | Same string, also used as tool/function name |
| `description` | Natural-language summary used during tool selection | Same string passed into OpenAI `functions[].description` |
| `input_schema` | JSON Schema describing arguments (Claude uses `input_schema` with `type: object`) | Converted verbatim and exposed via `functions[].parameters` |
| `output_schema` | JSON Schema describing the response payload | Used by the Local Skills Service for validation + optional response metadata |
| `handler` / `command` | Where the skill executes | Represented via `execution.target` and resolved by the Local Skills Service |

### Required SKILL.md structure

Every skill directory includes a `SKILL.md` with YAML frontmatter that supplies Level-1 metadata. Anthropic's constraints apply here as well:

```yaml
---
name: pdf-processing          # lowercase letters/numbers/hyphens, <= 64 chars
description: Extract text and tables from PDF files; trigger when users mention PDFs, forms, or document extraction.
---
```

- `name` must avoid reserved terms (`anthropic`, `claude`) and XML tags.
- `description` must be non-empty, <=1024 chars, and written in third person describing **what** and **when** to use the skill.

After the frontmatter comes the instruction body (Level 2). Additional markdown files (`FORMS.md`, `REFERENCE.md`, etc.) and scripts (`scripts/fill_form.py`) are Level 3 resources that Claude loads or executes as needed. OpenSkills tooling keeps this layout intact so a single skill package can serve Anthropic runtimes *and* the OpenAI wrapper.

## 2. Progressive disclosure model

Anthropic's docs stress staged loading to minimize context costs:

| Level | Loaded when | Token impact | Contents |
|-------|-------------|--------------|----------|
| **1. Metadata** | Always (startup) | ~100 tokens per skill | Frontmatter `name` + `description`; becomes part of system prompt so the agent knows the skill exists |
| **2. Instructions** | When triggered | <5k tokens | `SKILL.md` body with workflows, best practices, triggers |
| **3. Resources/scripts** | On demand | "Free" until executed/read | Linked markdown references, schemas, images, executable scripts (outputs only consume tokens) |

OpenSkills replicates this by exposing metadata as OpenAI tool definitions while streaming instructions/resources from the Local Skills Service only after the model selects a skill. That keeps parity with Claude's VM behavior even though OpenAI models lack native filesystem mounting.

Additional Claude-only metadata (e.g., `safety`, `visibility`, `auth`) map onto OpenSkills policy hooks:

- **Safety policy** ➜ `skill.policy.safety_tags` – wrapper filters skills according to tenant policy before exposing them.
- **Authentication** ➜ `skill.execution.auth` – the Local Skills Service injects secrets when invoking downstream systems.
- **Visibility** ➜ `skill.policy.visibility` – controls which clients can load the skill catalog.

## 3. Skill lifecycle

1. **Discovery**: Claude shares skill metadata in the system prompt. In OpenSkills we translate each skill frontmatter + manifest into an OpenAI tool/function definition while keeping the description phrasing (third-person triggers).
2. **Invocation**: Claude reads `SKILL.md` via bash after selecting a skill. In OpenSkills, when the model emits a `tool_calls` entry, the wrapper requests Level-2 content from the Local Skills Service and conveys it as tool output, essentially "reading" the file on behalf of the model.
3. **Execution**: For Level-3 resources the service reads additional files or runs scripts (e.g., `python scripts/fill_form.py`). The same outputs are streamed back through tool responses so the model sees deterministic results without ingesting all code.
4. **Resolution**: The wrapper feeds payloads/logs back to the model as tool responses, optionally chaining to further skills until the conversation completes.

## 4. Capability matrix

| Scenario | Claude Skills behavior | OpenSkills behavior |
|----------|------------------------|---------------------|
| Hosted Claude model | Native support | Not applicable |
| OpenAI hosted model | Requires wrapper to translate skills | Supported via SDK wrapper |
| Azure OpenAI | Same as OpenAI, add Azure credentials | Supported |
| Open-source model via OpenAI-compatible server (vLLM, llamafile, Ollama, Text-Generation-Inference, etc.) | No native skills | Supported if the gateway accepts OpenAI tool/function payloads |
| Direct local model (no OpenAI API) | Not supported | Use a shim server (e.g., llamafile HTTP, LiteLLM) to provide tool-call compatibility |

### Where Claude loads skills today

- **Claude API** – Requires `skills-2025-10-02`, `code-execution-2025-08-25`, and `files-api-2025-04-14` headers plus a `skill_id`. Skills run in the hosted code-execution container (no outbound network, fixed dependencies).
- **Claude Code** – Discovers custom skill folders in the repo or `~/.claude/skills/`.
- **Claude Agent SDK** – Loads `.claude/skills/` directories automatically when `"Skill"` is added to `allowed_tools`.
- **Claude.ai** – Supports pre-built skills and user-uploaded custom zip bundles (per-user scope).

OpenSkills focuses on giving OpenAI-compatible runtimes the same layout: we mount skill directories next to the Local Skills Service so Level-2/3 assets can be read and executed, regardless of provider.

## 5. Skill packaging patterns

- **Atomic HTTP skill** – Handler is a webhook; Local Skills Service proxies the request.
- **Function skill** – Handler is a local script or Python function executed inside the service.
- **Workflow skill** – Handler triggers an orchestrator (Temporal, Airflow) and streams status updates; the wrapper can wait or return job IDs.
- **Nested skill** – A skill can delegate to another skill; the service handles recursion and returns the aggregated output.

## 6. Compatibility notes

- Claude's `description` doubles as both marketing copy and router hint; keep third-person phrasing with explicit triggers.
- `input_schema.properties[].description` is essential—OpenAI tool selection accuracy decreases without it.
- Skill directories can contain large references; only pull them into responses when a model explicitly asks for them (progressive disclosure).
- Streaming responses must align with OpenAI's incremental tool chunk events; the wrapper buffers partial tool outputs until complete JSON arrives.

## 7. Security considerations

- Skills can exfiltrate data; implement allow/deny lists per workspace.
- The Local Skills Service must sandbox untrusted handlers (containers, firecracker, etc.).
- Log every invocation with correlation IDs to help audit.

With these mappings you can design skills exactly once and reuse them with Claude or any OpenAI-compatible runtime.
