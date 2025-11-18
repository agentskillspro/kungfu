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

response = skills.chat.completions.create(
    model="gpt-4o-mini",
    messages=[{"role": "user", "content": "Echo hello via the demo skill"}],
)
print(response.choices[0].message.content)
```

See `openskills/client.py` for details.
