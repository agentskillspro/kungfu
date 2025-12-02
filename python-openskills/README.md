# OpenSkills (Python)

A lightweight helper that wraps any OpenAI-compatible Chat Completions client and routes tool calls through the local Skills Service. It handles:

- Loading skill metadata from `GET /v1/skills` and translating it into OpenAI tool definitions.
- Injecting those tools into every chat request, defaulting to `tool_choice="auto"`.
- Executing skills via `/v1/skills/execute` whenever the model requests them, then appending tool responses back into the conversation loop.

The goal is to provide the same developer ergonomics Claude offers—filesystem-based skills, progressive disclosure, deterministic scripts—while keeping compatibility with existing OpenAI SDK usage.

## Install (local path)

```
pip install -e ./python-openskills
```

## Quickstart

```python
from openskills import OpenSkillsClient
from openai import OpenAI

base = OpenAI(api_key="sk-...", base_url="http://127.0.0.1:8080/v1")
skills = OpenSkillsClient(
    base_client=base,
    skills_service_url="http://127.0.0.1:8400",
)

# Chat Completions
response = skills.chat.completions.create(
    model="gpt-4o-mini",
    messages=[{"role": "user", "content": "Use demo-echo with message='hi'"}],
)
print(response.choices[0].message.content)

# Responses API
resp = skills.responses.create(
    model="gpt-4o-mini",
    input=[{"role": "user", "content": "Stream SKILL.md for demo-echo"}],
)
print(resp.output_text)
```

See `openskills/client.py` for details.

### Tool call patterns

The wrapper recognizes three structured requests the model can emit:

1. **Read files** – `{"action":"read","path":"SKILL.md","range":"0:4096"}` streams instruction content via `/v1/skills/content`.
2. **Execute scripts** – `{"action":"execute_script","script":"scripts/echo.py","argv":["--flag"]}` runs `scripts/*` helpers and returns stdout/stderr.
3. **Default execution** – omit `action` and provide arguments matching the skill’s `input_schema`. The wrapper validates inputs and outputs against the published schemas before returning them to the model.

All tool outputs stay as JSON (no double-encoded strings), so models can reason over them directly.

### Streaming

Both `chat.completions.create` and `responses.create` support `stream=True`. Example:

```python
stream = skills.chat.completions.create(
    model="gpt-4o-mini",
    messages=[{"role": "user", "content": "Plan using demo-echo"}],
    stream=True,
)
for chunk in stream:
    # chunk is whatever the base OpenAI SDK emits
    print(chunk)
```

The wrapper accumulates streamed tool-call metadata, executes the skill when the assistant requests it, and resumes streaming until the final answer is returned.

### Policy & hooks

You can restrict which skills are available and observe every invocation:

```python
def log_call(event):
    print("CALL", event)

def log_result(event):
    print("RESULT", event)

skills = OpenSkillsClient(
    base_client=base,
    skills_service_url="http://127.0.0.1:8400",
    allowed_skills=["demo-echo"],
    blocked_skills=["shell.exec"],
    on_skill_call=log_call,
    on_skill_result=log_result,
)
```

Blocked skills are removed from the tool list, and any attempt to call one raises an error so the model can fall back gracefully.
