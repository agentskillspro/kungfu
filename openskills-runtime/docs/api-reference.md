# API Reference

OpenSkills Runtime exposes a REST API for skill discovery and execution. The API is compatible with Claude Skills `/v1/skills` endpoints.

## Base URL

```
http://localhost:8400
```

With TLS:
```
https://localhost:8400
```

## Authentication

When `--api-key` is set, all `/v1/*` endpoints require the `X-API-Key` header:

```bash
curl -H "X-API-Key: your-secret-key" http://localhost:8400/v1/skills
```

Unauthenticated requests return:
```json
{
  "error": "Unauthorized",
  "message": "Missing or invalid API key"
}
```

## Endpoints

### Health Check

Check if the server is running.

```
GET /health
```

**Response:**
```json
{
  "status": "healthy",
  "version": "0.1.0"
}
```

---

### List Skills

Get all available skills with their metadata.

```
GET /v1/skills
```

**Response:**
```json
[
  {
    "name": "echo-test",
    "description": "Echoes input back with metadata",
    "runtime_type": "wasm",
    "dependencies": []
  },
  {
    "name": "hello-python",
    "description": "A Python skill that greets users",
    "runtime_type": "script",
    "dependencies": [
      "python:json",
      "python:os"
    ]
  }
]
```

**Fields:**

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | Skill identifier |
| `description` | string | What the skill does |
| `runtime_type` | string | `script`, `wasm`, or `none` |
| `dependencies` | array | Required dependencies |

---

### Execute Skill

Execute a skill with the provided arguments.

```
POST /v1/skills/execute
```

**Request Body:**
```json
{
  "skill_name": "echo-test",
  "arguments": {
    "message": "Hello, World!"
  },
  "limits": {
    "timeout_ms": 30000,
    "max_fuel": 10000000,
    "max_memory_mb": 128
  }
}
```

**Request Fields:**

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `skill_name` | string | Yes | Name of the skill to execute |
| `arguments` | object | Yes | Input arguments (passed to skill) |
| `limits.timeout_ms` | number | No | Execution timeout (default: 30000) |
| `limits.max_fuel` | number | No | CPU fuel limit for WASM |
| `limits.max_memory_mb` | number | No | Memory limit for WASM |

**Success Response:**
```json
{
  "status": "ok",
  "output": {
    "echo": "Hello, World!",
    "length": 13
  },
  "metadata": {
    "duration_ms": 5,
    "fuel_consumed": 3664,
    "memory_used_mb": 1,
    "logs": []
  }
}
```

**Error Response:**
```json
{
  "status": "error",
  "error": "Script execution timed out after 30000ms",
  "metadata": {
    "duration_ms": 30001,
    "logs": ["[stderr] Processing..."]
  }
}
```

**Response Fields:**

| Field | Type | Description |
|-------|------|-------------|
| `status` | string | `ok` or `error` |
| `output` | object | Skill output (JSON from stdout/return) |
| `error` | string | Error message (if status is error) |
| `metadata.duration_ms` | number | Execution time in milliseconds |
| `metadata.fuel_consumed` | number | WASM fuel used (WASM only) |
| `metadata.memory_used_mb` | number | Memory used (WASM only) |
| `metadata.logs` | array | Execution logs (stderr for scripts) |

---

### Get Skill Content

Retrieve the full SKILL.md content for a skill.

```
GET /v1/skills/content?name=echo-test
```

**Query Parameters:**

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| `name` | string | Yes | Skill name |

**Response:**
```json
{
  "name": "echo-test",
  "content": "---\nname: echo-test\ndescription: ...\n---\n\n# Echo Test\n\n..."
}
```

---

### Get Skill Info

Get detailed information about a skill including dependencies.

```
GET /v1/skills/info?name=hello-python
```

**Response:**
```json
{
  "name": "hello-python",
  "description": "A Python skill that greets users",
  "runtime_type": "script",
  "scripts": [
    {
      "path": "scripts/main.py",
      "script_type": "python"
    }
  ],
  "dependencies": [
    {
      "name": "python:json",
      "available": true
    },
    {
      "name": "system:curl",
      "available": true
    }
  ],
  "instructions": "# Hello Python\n\nA skill that greets users..."
}
```

---

## Error Codes

| HTTP Code | Meaning |
|-----------|---------|
| 200 | Success |
| 400 | Bad request (invalid JSON, missing fields) |
| 401 | Unauthorized (missing/invalid API key) |
| 404 | Skill not found |
| 429 | Rate limit exceeded |
| 500 | Internal server error |

**Error Response Format:**
```json
{
  "error": "Not Found",
  "message": "Skill 'unknown-skill' not found"
}
```

## Rate Limiting

When enabled with `--rate-limit`:

```bash
openskills serve --rate-limit 100 --rate-limit-burst 25
```

Exceeded requests return:
```json
{
  "error": "Too Many Requests",
  "message": "Rate limit exceeded. Try again later.",
  "retry_after": 1
}
```

Headers included:
```
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 0
X-RateLimit-Reset: 1699900000
Retry-After: 1
```

## Examples

### cURL

```bash
# List skills
curl http://localhost:8400/v1/skills

# Execute skill
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{
    "skill_name": "echo-test",
    "arguments": {"message": "Hello"}
  }'

# With authentication
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -H "X-API-Key: my-secret-key" \
  -d '{
    "skill_name": "hello-python",
    "arguments": {"name": "Alice"}
  }'
```

### Python

```python
import requests

BASE_URL = "http://localhost:8400"
API_KEY = "my-secret-key"

headers = {
    "Content-Type": "application/json",
    "X-API-Key": API_KEY
}

# List skills
skills = requests.get(f"{BASE_URL}/v1/skills", headers=headers).json()
print(f"Available skills: {[s['name'] for s in skills]}")

# Execute skill
response = requests.post(
    f"{BASE_URL}/v1/skills/execute",
    headers=headers,
    json={
        "skill_name": "echo-test",
        "arguments": {"message": "Hello from Python"}
    }
)

result = response.json()
if result["status"] == "ok":
    print(f"Output: {result['output']}")
else:
    print(f"Error: {result['error']}")
```

### JavaScript/Node.js

```javascript
const BASE_URL = 'http://localhost:8400';
const API_KEY = 'my-secret-key';

async function executeSkill(skillName, args) {
  const response = await fetch(`${BASE_URL}/v1/skills/execute`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-API-Key': API_KEY
    },
    body: JSON.stringify({
      skill_name: skillName,
      arguments: args
    })
  });

  return response.json();
}

// Usage
const result = await executeSkill('hello-python', { name: 'World' });
console.log(result.output.greeting);  // "Hello, World!"
```

## Prometheus Metrics

When enabled with `--metrics`:

```
GET /metrics
```

Available metrics:
```
# HELP openskills_requests_total Total HTTP requests
# TYPE openskills_requests_total counter
openskills_requests_total{method="POST",endpoint="/v1/skills/execute",status="200"} 42

# HELP openskills_skill_executions_total Total skill executions
# TYPE openskills_skill_executions_total counter
openskills_skill_executions_total{skill="echo-test",status="ok"} 35
openskills_skill_executions_total{skill="hello-python",status="ok"} 7

# HELP openskills_execution_duration_seconds Skill execution duration
# TYPE openskills_execution_duration_seconds histogram
openskills_execution_duration_seconds_bucket{skill="echo-test",le="0.01"} 30
```
