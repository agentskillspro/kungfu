# REST API Reference

Complete reference for the KungFu Runtime HTTP API.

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
# HELP kungfu_skills_total Total number of loaded skills
# TYPE kungfu_skills_total gauge
kungfu_skills_total 12

# HELP kungfu_executions_total Total skill executions
# TYPE kungfu_executions_total counter
kungfu_executions_total{skill="calculator",status="success"} 150
kungfu_executions_total{skill="calculator",status="error"} 5

# HELP kungfu_execution_duration_seconds Skill execution duration
# TYPE kungfu_execution_duration_seconds histogram
kungfu_execution_duration_seconds_bucket{skill="calculator",le="0.01"} 120
kungfu_execution_duration_seconds_bucket{skill="calculator",le="0.1"} 148
kungfu_execution_duration_seconds_bucket{skill="calculator",le="1"} 150
kungfu_execution_duration_seconds_sum{skill="calculator"} 4.5
kungfu_execution_duration_seconds_count{skill="calculator"} 150
```

---

### Dashboard Stats

Get aggregate stats for the dashboard.

```http
GET /v1/dashboard/stats
```

**Response:**

```json
{
  "total_skills": 12,
  "execution_modes": { "script": 8, "wasm": 4 },
  "total_executions": 150,
  "total_scans": 10,
  "clean_skills": 8,
  "warning_skills": 1,
  "critical_skills": 0
}
```

---

## Package Manager

### Search Packages

Search for skills across all configured registries.

```http
GET /v1/packages/search?q={query}&verified_only={true|false}
```

**Parameters:**

| Parameter | Required | Description |
|-----------|----------|-------------|
| q | Yes | Search query |
| verified_only | No | Only return verified packages |

**Response:**

```json
{
  "results": [
    {
      "name": "pdf-processor",
      "version": "1.2.0",
      "description": "Process PDF documents",
      "author": "claudeskillspro",
      "downloads": 1500,
      "verified": true,
      "tags": ["pdf", "document"],
      "dependencies": []
    }
  ]
}
```

---

### List Installed Packages

```http
GET /v1/packages/installed
```

**Response:**

```json
{
  "packages": [
    {
      "name": "calculator",
      "version": "1.0.0",
      "installed_at": "2025-01-15T10:30:00Z",
      "pinned": false,
      "source_registry": "claudeskillspro"
    }
  ]
}
```

---

### Install Package

```http
POST /v1/packages/install
Content-Type: application/json
```

**Request Body:**

```json
{
  "name": "pdf-processor",
  "version": "1.2.0",
  "scan_after_install": true,
  "install_deps": true
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| name | string | Yes | Package name |
| version | string | No | Specific version (latest if omitted) |
| scan_after_install | bool | No | Run security scan after install |
| install_deps | bool | No | Also install dependencies |

**Response:**

```json
{
  "success": true,
  "name": "pdf-processor",
  "version": "1.2.0",
  "already_installed": false,
  "scan_result": {
    "skill_name": "pdf-processor",
    "overall_status": "CLEAN",
    "issues": [],
    "summary": "No issues found"
  }
}
```

---

### Uninstall Package

```http
POST /v1/packages/{name}/uninstall
```

**Response:**

```json
{ "success": true }
```

---

### Pin Package

Lock a package to its current version (skip during upgrades).

```http
POST /v1/packages/{name}/pin
```

**Response:**

```json
{ "success": true }
```

---

### Unpin Package

```http
POST /v1/packages/{name}/unpin
```

**Response:**

```json
{ "success": true }
```

---

### Upgrade Packages

Upgrade all unpinned packages (or a specific one).

```http
POST /v1/packages/upgrade
Content-Type: application/json
```

**Request Body:**

```json
{
  "name": "calculator"
}
```

Omit `name` to upgrade all unpinned packages.

**Response:**

```json
{
  "success": true,
  "upgraded": [
    { "name": "calculator", "version": "1.1.0", "already_installed": false }
  ]
}
```

---

### Get Package Dependencies

```http
GET /v1/packages/{name}/dependencies
```

**Response:**

```json
{
  "dependencies": ["base-utils", "json-parser"],
  "missing": ["json-parser"]
}
```

---

## Registry Management

### List Registries

```http
GET /v1/registries
```

**Response:**

```json
{
  "registries": [
    {
      "name": "claudeskillspro",
      "url": "https://raw.githubusercontent.com/claudeskillspro/kungfu-registry/main",
      "registry_type": "github",
      "enabled": true,
      "priority": 100,
      "last_sync": "2025-01-15T10:30:00Z"
    }
  ]
}
```

---

### Add Registry

```http
POST /v1/registries
Content-Type: application/json
```

**Request Body:**

```json
{
  "name": "my-private",
  "url": "https://registry.example.com",
  "registry_type": "standard",
  "priority": 50
}
```

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| name | string | Yes | Registry identifier |
| url | string | Yes | Registry base URL |
| registry_type | string | Yes | `standard` or `github` |
| github_repo | string | No | GitHub `owner/repo` (for github type) |
| branch | string | No | Git branch [default: main] |
| priority | int | No | Priority (higher = preferred) |

---

### Remove Registry

```http
DELETE /v1/registries/{name}
```

**Response:**

```json
{ "success": true }
```

---

### Update Registry

Sync a single registry's index.

```http
POST /v1/registries/{name}/update
```

**Response:**

```json
{
  "success": true,
  "skills_count": 42
}
```

---

### Update All Registries

```http
POST /v1/registries/update
```

**Response:**

```json
{
  "success": true,
  "skills_count": 150,
  "registries_updated": 3
}
```

---

## Security Scanner

### Scan Skill

Run a security scan on a specific skill.

```http
POST /v1/security/scan
Content-Type: application/json
```

**Request Body:**

```json
{
  "skill_name": "my-skill"
}
```

**Response:**

```json
{
  "skill_name": "my-skill",
  "skill_path": "/home/user/.kungfu/skills/my-skill",
  "overall_status": "WARNING",
  "issues": [
    {
      "severity": "Warning",
      "category": "Url",
      "message": "External URL found in skill code",
      "file": "scripts/main.py",
      "line": 15,
      "recommendation": "Verify this URL is trusted"
    }
  ],
  "urls_found": [
    {
      "url": "https://api.example.com/data",
      "file": "scripts/main.py",
      "line": 15,
      "context": "requests.get('https://api.example.com/data')",
      "reputation": "Unknown"
    }
  ],
  "patterns_found": [],
  "summary": "1 warning found",
  "scan_time": "2025-01-15T10:30:00Z"
}
```

**Status Values:** `CLEAN`, `WARNING`, `CRITICAL`, `ERROR`

**Issue Severities:** `Info`, `Warning`, `Critical`

**Issue Categories:** `Url`, `DangerousPattern`, `HiddenCharacter`, `Obfuscation`, `FileAccess`, `NetworkAccess`, `Dependency`, `PromptInjection`, `Other`

---

### Get Scan Results

Get the latest scan result for each skill.

```http
GET /v1/security/scans
```

**Response:**

```json
{
  "results": [
    {
      "id": 1,
      "skill_name": "calculator",
      "overall_status": "CLEAN",
      "issues": [],
      "urls_found": [],
      "patterns_found": [],
      "summary": "No issues found",
      "scan_time": "2025-01-15T10:30:00Z"
    }
  ]
}
```

---

### Get Skill Scan History

Get all past scan results for a specific skill.

```http
GET /v1/security/scans/{skill_name}
```

**Response:**

```json
{
  "skill_name": "calculator",
  "results": [
    {
      "id": 2,
      "overall_status": "CLEAN",
      "scan_time": "2025-01-15T10:30:00Z",
      "issues": [],
      "summary": "No issues found"
    },
    {
      "id": 1,
      "overall_status": "WARNING",
      "scan_time": "2025-01-14T09:00:00Z",
      "issues": [{ "severity": "Warning", "message": "..." }],
      "summary": "1 warning found"
    }
  ]
}
```

---

### Get Security Summary

Aggregate security stats across all skills.

```http
GET /v1/security/summary
```

**Response:**

```json
{
  "total_skills": 12,
  "total_scanned": 10,
  "clean": 8,
  "warning": 1,
  "critical": 0,
  "error": 1,
  "not_scanned": 2
}
```

---

### Scan All Skills

Scan every registered skill sequentially.

```http
POST /v1/security/scan-all
```

**Response:**

```json
{
  "total": 12,
  "results": [
    { "skill_name": "calculator", "overall_status": "CLEAN", "..." : "..." }
  ],
  "errors": [
    { "skill_name": "broken-skill", "error": "Skill directory not found" }
  ]
}
```

---

## Web UI

The embedded Web UI is served at `/ui` when the server is running. It provides a visual interface for:

- Dashboard with skill/execution/security stats
- Skill browsing, editing, and execution
- Package management (search, install, upgrade, pin)
- Security scanning and result history
- Registry management

```http
GET /ui
```

No authentication is required for the UI static assets. API calls from the UI use the same authentication as direct API access.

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
