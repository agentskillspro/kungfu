# API Comparison: Claude vs OpenSkills

This document compares Claude's Skills API with OpenSkills REST API.

## Architectural Difference

| Aspect | Claude | OpenSkills |
|--------|--------|------------|
| **Execution Model** | LLM reads files and executes scripts directly (code_execution tool) | Separate service executes skills, LLM calls API |
| **Use Case** | Claude with container access | Any LLM without code execution |
| **Skill Discovery** | Built-in to Claude | Via REST API or XML prompt |

**Why the difference?**
OpenSkills is designed for LLMs that DON'T have code_execution capability (GPT-4, Llama, Mistral, local models).

---

## Skill Management APIs

### Create Skill

**Claude API:**
```python
from anthropic import Anthropic

client = Anthropic()
skill = client.beta.skills.create(
    files=[{
        "type": "skill_md",
        "content": open("SKILL.md").read()
    }]
)
print(skill.id)  # skill_xxx
```

**OpenSkills API:**
```bash
curl -X POST http://localhost:8400/v1/skills \
  -H "Content-Type: application/json" \
  -d '{
    "name": "my-skill",
    "skill_md": "---\nname: my-skill\ndescription: ...\n---\n# My Skill..."
  }'
```

### List Skills

**Claude API:**
```python
skills = client.beta.skills.list()
for skill in skills.data:
    print(skill.id, skill.name)
```

**OpenSkills API:**
```bash
curl http://localhost:8400/v1/skills

# Response:
{
  "skills": [
    {
      "name": "my-skill",
      "description": "What it does",
      "version": "1.0.0",
      "runtime_type": "script"
    }
  ]
}
```

### Delete Skill

**Claude API:**
```python
client.beta.skills.delete(skill_id="skill_xxx")
```

**OpenSkills API:**
```bash
curl -X DELETE http://localhost:8400/v1/skills/my-skill
```

---

## Skill Execution

### Claude Approach (code_execution)

Claude reads skill files and executes scripts directly:

```python
from anthropic import Anthropic

client = Anthropic()
response = client.beta.messages.create(
    model="claude-sonnet-4-5-20250929",
    max_tokens=1024,
    container={
        "skills": [
            {"type": "custom", "skill_id": "skill_xxx", "version": "latest"}
        ]
    },
    tools=[
        {"type": "code_execution_20250825", "name": "code_execution"}
    ],
    messages=[
        {"role": "user", "content": "Use my-skill to process this data"}
    ]
)
```

### OpenSkills Approach (REST API)

OpenSkills provides a REST endpoint that any LLM can call:

```bash
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{
    "skill_name": "my-skill",
    "arguments": {"data": "hello world"}
  }'

# Response:
{
  "status": "ok",
  "output": {
    "result": "processed"
  },
  "metadata": {
    "duration_ms": 42
  }
}
```

### Integration with Any LLM

```python
import openai

# Configure client to use OpenSkills
client = openai.OpenAI(
    base_url="http://localhost:8400/v1"
)

# Skills appear as tools
response = client.chat.completions.create(
    model="gpt-4",
    messages=[
        {"role": "user", "content": "Process this data using my-skill"}
    ],
    tools=[{
        "type": "function",
        "function": {
            "name": "my-skill",
            "description": "What it does",
            "parameters": {
                "type": "object",
                "properties": {
                    "data": {"type": "string"}
                }
            }
        }
    }]
)
```

---

## Version Management

### Create Version

**Claude API:**
```python
version = client.beta.skills.versions.create(
    skill_id="skill_xxx",
    files=[{
        "type": "skill_md",
        "content": updated_content
    }]
)
print(version.version)  # 1736438400000
```

**OpenSkills API:**
```bash
curl -X POST http://localhost:8400/v1/skills/my-skill/versions \
  -H "Content-Type: application/json" \
  -d '{"changelog": "Added new feature"}'

# Response:
{
  "skill_name": "my-skill",
  "version": "1736438400000",
  "content_hash": "abc123...",
  "created_at": "2025-01-09T12:00:00Z",
  "changelog": "Added new feature"
}
```

### List Versions

**Claude API:**
```python
versions = client.beta.skills.versions.list(skill_id="skill_xxx")
```

**OpenSkills API:**
```bash
curl http://localhost:8400/v1/skills/my-skill/versions
```

### Use Specific Version

**Claude API:**
```python
container={
    "skills": [
        {"skill_id": "skill_xxx", "version": "1736438400000"}
    ]
}
```

**OpenSkills API:**
```bash
curl http://localhost:8400/v1/skills/my-skill/versions/1736438400000
```

---

## Container/Session Management

### Claude Approach

```python
# First request - create container
response1 = client.beta.messages.create(
    container={"skills": [{"skill_id": "xxx"}]},
    ...
)
container_id = response1.container.id

# Subsequent requests - reuse container
response2 = client.beta.messages.create(
    container={"id": container_id},
    ...
)
```

### OpenSkills Approach

```bash
# First request - create container
curl -X POST http://localhost:8400/v1/skills/execute \
  -d '{
    "skill_name": "data-processor",
    "arguments": {"data": "..."},
    "container": {
      "skills": ["data-processor", "chart-generator"]
    }
  }'

# Response includes container ID:
{
  "status": "ok",
  "output": {...},
  "container": {
    "id": "cnt_01HX5K8V9M2N3P4Q5R6S7T8U9V",
    "expires_at": "2025-01-10T12:00:00Z"
  }
}

# Subsequent requests - reuse container
curl -X POST http://localhost:8400/v1/skills/execute \
  -d '{
    "skill_name": "chart-generator",
    "arguments": {"format": "png"},
    "container": {
      "id": "cnt_01HX5K8V9M2N3P4Q5R6S7T8U9V"
    }
  }'
```

---

## Skill Discovery

### Claude Approach

Skills are automatically available to Claude when added to a container.

### OpenSkills XML Prompt Format

For Claude integration, OpenSkills provides an XML format:

```bash
curl http://localhost:8400/v1/skills/prompt-xml

# Response:
<available_skills>
  <skill>
    <name>my-skill</name>
    <description>What this skill does</description>
    <location>/skills/my-skill/SKILL.md</location>
  </skill>
</available_skills>
```

This can be injected into a Claude system prompt for skill discovery.

---

## API Endpoint Reference

### Claude API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/v1/skills` | POST | Create skill |
| `/v1/skills` | GET | List skills |
| `/v1/skills/{id}` | GET | Get skill |
| `/v1/skills/{id}` | DELETE | Delete skill |
| `/v1/skills/{id}/versions` | POST | Create version |
| `/v1/skills/{id}/versions` | GET | List versions |

### OpenSkills API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/v1/skills` | GET | List skills |
| `/v1/skills` | POST | Create skill |
| `/v1/skills/{name}` | GET | Get skill details |
| `/v1/skills/{name}` | DELETE | Delete skill |
| `/v1/skills/{name}/versions` | GET | List versions |
| `/v1/skills/{name}/versions` | POST | Create version |
| `/v1/skills/{name}/versions/{version}` | GET | Get version |
| `/v1/skills/{name}/versions/{version}` | DELETE | Delete version |
| `/v1/skills/execute` | POST | Execute skill |
| `/v1/skills/execute-script` | POST | Execute script skill |
| `/v1/skills/content` | GET | Get skill content |
| `/v1/skills/validate` | POST | Validate skill |
| `/v1/skills/prompt-xml` | GET | Get XML prompt format |
| `/v1/containers/{id}` | GET | Get container |
| `/v1/containers/{id}` | DELETE | Delete container |
| `/v1/containers/{id}/files` | GET | List container files |
| `/v1/containers/{id}/files/*` | GET | Get container file |

---

## Feature Comparison Matrix

| Feature | Claude API | OpenSkills |
|---------|-----------|------------|
| Skill creation | `POST /v1/skills` | `POST /v1/skills` |
| Skill listing | `GET /v1/skills` | `GET /v1/skills` |
| Skill deletion | `DELETE /v1/skills/{id}` | `DELETE /v1/skills/{name}` |
| Version management | `POST /v1/skills/{id}/versions` | `POST /v1/skills/{name}/versions` |
| Skill execution | code_execution tool | `POST /v1/skills/execute` |
| Container state | Container API | Container API |
| XML prompt format | N/A | `GET /v1/skills/prompt-xml` |
| WASM sandboxing | No | Yes |
| Resource limits | No | Yes |
| Hot reload | No | Yes |
| Multi-provider | No | Yes |
