# REST API Reference

Complete reference for the OpenSkills Runtime HTTP API.

## Base URL

```
http://localhost:8400
```

With TLS:
```
https://localhost:8400
```

## Authentication

When API key is configured, include the header:

```
X-API-Key: your-secret-key
```

## Endpoints

### Health Check

Check if the server is running.

```http
GET /health
```

**Response:**

```json
{
  "status": "healthy",
  "version": "0.1.0",
  "skills_loaded": 12,
  "uptime_seconds": 3600
}
```

**Status Codes:**

| Code | Description |
|------|-------------|
| 200 | Server is healthy |
| 503 | Server is unhealthy |

---

### List Skills

Get all available skills.

```http
GET /v1/skills
```

**Headers:**

| Header | Required | Description |
|--------|----------|-------------|
| X-API-Key | If configured | API key |

**Response:**

```json
{
  "skills": [
    {
      "name": "calculator",
      "description": "Evaluates mathematical expressions safely.",
      "execution_mode": "wasm",
      "verified": true
    },
    {
      "name": "echo-test",
      "description": "Echoes back the input message.",
      "execution_mode": "script",
      "verified": false
    }
  ]
}
```

**Status Codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |

---

### Get Skill Content

Get the full SKILL.md content for a skill.

```http
GET /v1/skills/content?name={skill_name}
```

**Parameters:**

| Parameter | Required | Description |
|-----------|----------|-------------|
| name | Yes | Skill name |

**Response:**

```json
{
  "name": "calculator",
  "content": "---\nname: calculator\ndescription: ...\n---\n\n# Calculator\n\n..."
}
```

**Status Codes:**

| Code | Description |
|------|-------------|
| 200 | Success |
| 401 | Missing or invalid API key |
| 404 | Skill not found |

---

### Execute Skill

Execute a skill with input arguments.

```http
POST /v1/skills/execute
Content-Type: application/json
```

**Request Body:**

```json
{
  "skill_name": "calculator",
  "arguments": {
    "expression": "2 + 2 * 3"
  }
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| skill_name | string | Yes | Name of the skill |
| arguments | object | Yes | Input arguments |

**Response (Success):**

```json
{
  "status": "ok",
  "output": {
    "result": 8
  },
  "metadata": {
    "duration_ms": 15,
    "execution_mode": "wasm",
    "fuel_consumed": 12345
  }
}
```

**Response (Error):**

```json
{
  "status": "error",
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "Missing required field: expression"
  },
  "metadata": {
    "duration_ms": 2
  }
}
```

**Status Codes:**

| Code | Description |
|------|-------------|
| 200 | Execution completed (check status field) |
| 400 | Invalid request body |
| 401 | Missing or invalid API key |
| 404 | Skill not found |
| 429 | Rate limited |
| 500 | Server error |

**Metadata Fields:**

| Field | Type | Description |
|-------|------|-------------|
| duration_ms | integer | Execution time in milliseconds |
| execution_mode | string | "wasm" or "script" |
| fuel_consumed | integer | CPU fuel used (WASM only) |
| memory_used_kb | integer | Peak memory usage |

---

### Metrics

Prometheus metrics endpoint (when enabled).

```http
GET /metrics
```

**Response:**

```
# HELP openskills_skills_total Total number of loaded skills
# TYPE openskills_skills_total gauge
openskills_skills_total 12

# HELP openskills_executions_total Total skill executions
# TYPE openskills_executions_total counter
openskills_executions_total{skill="calculator",status="success"} 150
openskills_executions_total{skill="calculator",status="error"} 5

# HELP openskills_execution_duration_seconds Skill execution duration
# TYPE openskills_execution_duration_seconds histogram
openskills_execution_duration_seconds_bucket{skill="calculator",le="0.01"} 120
openskills_execution_duration_seconds_bucket{skill="calculator",le="0.1"} 148
openskills_execution_duration_seconds_bucket{skill="calculator",le="1"} 150
openskills_execution_duration_seconds_sum{skill="calculator"} 4.5
openskills_execution_duration_seconds_count{skill="calculator"} 150
```

---

## Error Responses

All errors follow this format:

```json
{
  "error": {
    "code": "ERROR_CODE",
    "message": "Human-readable message",
    "details": {}
  }
}
```

### Error Codes

| Code | HTTP Status | Description |
|------|-------------|-------------|
| `INVALID_REQUEST` | 400 | Malformed request |
| `UNAUTHORIZED` | 401 | Missing or invalid API key |
| `NOT_FOUND` | 404 | Skill not found |
| `VALIDATION_ERROR` | 400 | Input validation failed |
| `EXECUTION_ERROR` | 200 | Skill execution failed |
| `TIMEOUT` | 200 | Skill timed out |
| `RATE_LIMITED` | 429 | Too many requests |
| `INTERNAL_ERROR` | 500 | Server error |

---

## Rate Limiting

When rate limiting is enabled, responses include headers:

| Header | Description |
|--------|-------------|
| X-RateLimit-Limit | Requests allowed per window |
| X-RateLimit-Remaining | Requests remaining |
| X-RateLimit-Reset | Seconds until reset |

**Rate Limited Response:**

```http
HTTP/1.1 429 Too Many Requests
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 0
X-RateLimit-Reset: 45

{
  "error": {
    "code": "RATE_LIMITED",
    "message": "Rate limit exceeded. Try again in 45 seconds."
  }
}
```

---

## Examples

### cURL

```bash
# List skills
curl http://localhost:8400/v1/skills

# Execute skill
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "calculator", "arguments": {"expression": "2+2"}}'

# With authentication
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -H "X-API-Key: your-secret-key" \
  -d '{"skill_name": "calculator", "arguments": {"expression": "2+2"}}'
```

### Python

```python
import requests

BASE_URL = "http://localhost:8400"
API_KEY = "your-secret-key"

headers = {
    "Content-Type": "application/json",
    "X-API-Key": API_KEY
}

# List skills
response = requests.get(f"{BASE_URL}/v1/skills", headers=headers)
skills = response.json()["skills"]

# Execute skill
response = requests.post(
    f"{BASE_URL}/v1/skills/execute",
    headers=headers,
    json={
        "skill_name": "calculator",
        "arguments": {"expression": "2 + 2"}
    }
)
result = response.json()

if result["status"] == "ok":
    print(f"Result: {result['output']}")
else:
    print(f"Error: {result['error']['message']}")
```

### JavaScript

```javascript
const BASE_URL = 'http://localhost:8400';
const API_KEY = 'your-secret-key';

// List skills
const skillsResponse = await fetch(`${BASE_URL}/v1/skills`, {
  headers: { 'X-API-Key': API_KEY }
});
const { skills } = await skillsResponse.json();

// Execute skill
const executeResponse = await fetch(`${BASE_URL}/v1/skills/execute`, {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    'X-API-Key': API_KEY
  },
  body: JSON.stringify({
    skill_name: 'calculator',
    arguments: { expression: '2 + 2' }
  })
});
const result = await executeResponse.json();

if (result.status === 'ok') {
  console.log('Result:', result.output);
} else {
  console.error('Error:', result.error.message);
}
```
