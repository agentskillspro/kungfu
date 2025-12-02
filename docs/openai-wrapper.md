# OpenAI SDK Wrapper

The OpenSkills wrapper sits on top of OpenAI-compatible SDKs and introduces the Claude Skills abstractions. This guide covers the architecture, API surface, and integration strategies.

## Goals

- Zero changes to application prompts beyond adding the wrapper.
- Compatible with OpenAI's `Responses API`, legacy `Chat Completions`, and streaming.
- Works with official `openai` Node/Python SDKs and compatibles (litellm, llama-cpp-python client, etc.).

## High-level flow

1. Load a skill catalog (`skills/*.yaml`) plus the associated filesystem bundles (metadata + instructions + resources).
2. Filter skills by tenant/policy.
3. Convert each skill's metadata (frontmatter name + description) to an OpenAI `tool` (function-calling format). This is Claude's Level-1 loading stage.
4. On every OpenAI request:
   - Inject the skill definitions.
   - Watch for tool invocation events.
   - When the model selects a skill, stream Level-2 instructions by calling `GET /v1/skills/content`.
   - If instructions reference scripts/resources, call `POST /v1/skills/execute-script` or additional `content` fetches.
   - Feed service responses back as tool output.
5. Return the final model response untouched.

## Wrapper interfaces

```ts
// TypeScript pseudo API
import { createOpenSkillsClient } from "@openskills/wrapper";
import OpenAI from "openai";

const baseClient = new OpenAI({ apiKey: process.env.OPENAI_KEY, baseURL });
const skillsClient = await createOpenSkillsClient({
  baseClient,
  skillsDir: "./skills",
  policy: {
    allowedSkills: ["search", "code.scan"],
    blockedSkills: ["shell.exec"],
  },
  serviceEndpoint: "http://127.0.0.1:8400",
});

const response = await skillsClient.responses.create({
  model: "gpt-4o-mini",
  input: [{ role: "user", content: "Summarize PR #42" }],
});
```

### Tool-call conventions

The wrapper inspects each tool call before choosing how to satisfy it:

- `{"action": "read", "path": "SKILL.md", "range": "0:2048"}` – streams instruction or reference files by calling `GET /v1/skills/content`. The optional `range` argument mirrors `start:end` byte offsets so the model can mimic `head`/`tail`.
- `{"action": "execute_script", "script": "scripts/echo.py", "argv": ["--flag"]}` – runs arbitrary helpers inside the skill directory via `POST /v1/skills/execute-script`. Any remaining arguments become JSON-encoded stdin.
- Default (no `action`) – validates arguments against the skill’s `input_schema` and invokes `/v1/skills/execute`, then validates stdout against `output_schema`. The wrapper returns structured JSON back to the model, so it no longer needs to parse quoted strings.

Both `chat.completions.create` and `responses.create` go through the same pipeline. When using the Responses API, the wrapper also calls `responses.submit_tool_outputs` on your behalf.

### Configuration options

| Option | Description |
|--------|-------------|
| `skillsDir` or `skills` | Path to catalog or inline skill objects |
| `policy` | Allow/deny list (`allowedSkills`, `blockedSkills`) plus future controls like rate/cost limits |
| `serviceEndpoint` | URL for Local Skills Service (REST/gRPC) |
| `onSkillCall` | Hook invoked before executing a skill; receives `{ skill, action, arguments }` |
| `onSkillResult` | Hook invoked after execution; receives `{ skill, action, arguments, result }` |
| `logger` | Optional logger instance |

### Policy + hooks

When you set `policy.allowedSkills`, only those skills appear in the injected tool list. Any call to a blocked/unknown skill is rejected so the model can retry or fall back. Hooks (`onSkillCall`, `onSkillResult`) run synchronously; use them to stream audit logs, enforce custom quotas, or trace every invocation.

## Request lifecycle details

1. **Prepare tools** – The wrapper lazily reads skills and normalizes them into OpenAI `tools` objects.
2. **Send request** – The wrapper calls `baseClient.responses.create` (or `.chat.completions.create`) including the `tools` array and `tool_choice: "auto"`.
3. **Handle tool calls** – When the model emits `tool_calls`, the wrapper loops through each call:
   1. Parse JSON arguments (validate against `input_schema`).
   2. Call `/v1/skills/content` to fetch the relevant instruction file (`SKILL.md`, `FORMS.md`, etc.) if the model asked to \"read\" something. Alternately call `/v1/skills/execute` or `/v1/skills/execute-script` when the call represents an action.
   3. Receive `{ output, status, logs }` and validate using `output_schema`.
   4. Submit a tool response event back to OpenAI (Responses API) or append to `messages` (Chat Completions) and continue the conversation until the model stops.
4. **Return final answer** – Once the model stops calling tools, the wrapper resolves the promise to the user.

## Streaming support

For streaming, the wrapper proxies each delta event to the caller while intercepting tool call chunks. Once the Local Skills Service returns a result (file contents, script output, or executor payload), we emit a `tool_call.delta` followed by a final `tool_call.completed` event to keep parity with OpenAI semantics. When instructions span multiple files we send multiple tool deltas, replicating Claude's pattern of sequential `bash: cat ...` outputs.

## Error handling strategies

- **Validation failure** – Return a tool error payload and let the model retry with corrected arguments.
- **Skill timeout** – Include a partial result with `status: "timeout"` and the wrapper will instruct the model to degrade gracefully.
- **Service unavailable** – Wrapper removes the skill set from the current request and logs a warning.

## Multi-provider support

Because LiteLLM / llamafile / vLLM expose OpenAI-compatible tool APIs, the wrapper can talk to them directly. Provide their base URL when creating the base client. Skills continue to run via the Local Skills Service regardless of model host.

## Testing strategy

- Unit-test skill normalization (Claude schema ➜ OpenAI tool schema).
- Contract-test the Local Skills Service using fixtures for `input_schema` / `output_schema`.
- E2E test with mock OpenAI server emitting tool calls to ensure wrapper loops correctly.

## Next steps

Implementation guidance lives in `docs/roadmap.md`. Contributions welcome!

### Python reference implementation

See `python-openskills/openskills/client.py` for a concrete wrapper around the official `openai` Python SDK. Usage:

```python
from openai import OpenAI
from openskills import OpenSkillsClient

base = OpenAI()
skills = OpenSkillsClient(base_client=base, skills_service_url="http://127.0.0.1:8400")

response = skills.chat.completions.create(
    model="gpt-4o-mini",
    messages=[{"role": "user", "content": "Use demo-echo to repeat 'hello'"}],
)
print(response.choices[0].message.content)
```

This client handles tool injection + execution loop automatically.
