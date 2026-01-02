# Skill Authoring Guide

A comprehensive guide to creating high-quality skills.

## Planning Your Skill

Before writing code, answer these questions:

1. **What problem does this skill solve?**
2. **Who will use it (LLM or human)?**
3. **What inputs does it need?**
4. **What outputs does it produce?**
5. **What capabilities does it require?**

## Skill Anatomy

```
my-skill/
├── SKILL.md           # Manifest + documentation
├── scripts/           # Implementation (pick one)
│   └── main.py
├── skill.wasm         # Or WASM module
└── resources/         # Optional data files
    └── templates.json
```

## Writing SKILL.md

### The Frontmatter

```yaml
---
name: my-skill
description: |
  Concise description of what this skill does.
  Use when you need to accomplish X.

# Optional: runtime configuration
runtime:
  timeout_ms: 30000
  max_memory_mb: 128

# Optional: capability requirements
capabilities:
  network: outbound
  http: true
  env_vars:
    - API_KEY

# Optional: input/output schemas
input_schema:
  type: object
  properties:
    query:
      type: string
      description: The search query
  required: [query]

output_schema:
  type: object
  properties:
    results:
      type: array
---
```

### The Description

The description is critical - it's what the LLM sees when deciding which skill to use.

**Good descriptions:**

```yaml
description: |
  Converts PDF documents to plain text.
  Use when you need to extract readable text from PDF files.
  Supports multi-page documents up to 50MB.
```

```yaml
description: |
  Calculates shipping costs between locations.
  Use when you need to estimate delivery costs or compare carriers.
  Requires origin and destination addresses.
```

**Bad descriptions:**

```yaml
description: PDF utility  # Too vague
```

```yaml
description: |
  This skill is a comprehensive document processing solution
  that leverages advanced algorithms to...  # Too verbose
```

### The Body

Structure the markdown body for the LLM:

```markdown
# Skill Name

Brief overview paragraph.

## Usage

Explain how to call this skill with example inputs.

```json
{
  "query": "example input"
}
```

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| query | string | Yes | What to search for |
| limit | integer | No | Max results (default: 10) |

## Output

Describe what the skill returns.

```json
{
  "results": [...],
  "total": 42
}
```

## Examples

### Example 1: Basic Usage

Input:
```json
{"query": "hello"}
```

Output:
```json
{"results": ["Hello World"]}
```

### Example 2: With Options

Input:
```json
{"query": "hello", "limit": 5}
```

## Notes

- Important limitations or requirements
- Performance considerations
- Error handling guidance
```

## Implementation Patterns

### Python Template

```python
#!/usr/bin/env python3
"""
Skill: my-skill
Description: What this skill does.
"""

import json
import os
import sys
from typing import Any


def main() -> None:
    """Entry point for skill execution."""
    try:
        data = read_input()
        result = process(data)
        write_output(result)
    except Exception as e:
        write_error(str(e))
        sys.exit(1)


def read_input() -> dict[str, Any]:
    """Read and parse input from environment or stdin."""
    input_json = os.environ.get('SKILL_INPUT')
    if not input_json:
        input_json = sys.stdin.read()

    if not input_json:
        raise ValueError("No input provided")

    return json.loads(input_json)


def process(data: dict[str, Any]) -> dict[str, Any]:
    """
    Main skill logic.

    Args:
        data: Parsed input data

    Returns:
        Result dictionary
    """
    # Validate required fields
    if 'query' not in data:
        raise ValueError("Missing required field: query")

    query = data['query']
    limit = data.get('limit', 10)

    # Your logic here
    results = do_something(query, limit)

    return {
        "results": results,
        "total": len(results)
    }


def do_something(query: str, limit: int) -> list:
    """Actual skill implementation."""
    # Replace with your logic
    return [f"Result for: {query}"]


def write_output(result: dict[str, Any]) -> None:
    """Write result to stdout as JSON."""
    print(json.dumps(result))


def write_error(message: str) -> None:
    """Write error to stdout as JSON."""
    print(json.dumps({
        "error": {
            "message": message
        }
    }))


if __name__ == '__main__':
    main()
```

### Bash Template

```bash
#!/bin/bash
set -eo pipefail

# Skill: my-skill
# Description: What this skill does.

#--- Functions ---

error_exit() {
    local message="$1"
    jq -n --arg msg "$message" '{"error": {"message": $msg}}'
    exit 1
}

read_input() {
    local input="${SKILL_INPUT:-$(cat)}"
    if [ -z "$input" ]; then
        error_exit "No input provided"
    fi
    echo "$input"
}

#--- Main ---

INPUT=$(read_input)

# Validate required fields
QUERY=$(echo "$INPUT" | jq -r '.query // empty')
if [ -z "$QUERY" ]; then
    error_exit "Missing required field: query"
fi

LIMIT=$(echo "$INPUT" | jq -r '.limit // 10')

# Your logic here
RESULTS=$(process_query "$QUERY" "$LIMIT")

# Output result
jq -n --argjson results "$RESULTS" '{
    "results": $results,
    "total": ($results | length)
}'
```

## Input Validation

### Using JSON Schema

```yaml
input_schema:
  type: object
  properties:
    email:
      type: string
      format: email
      description: User email address
    age:
      type: integer
      minimum: 0
      maximum: 150
    tags:
      type: array
      items:
        type: string
      maxItems: 10
  required:
    - email
  additionalProperties: false
```

### Manual Validation

```python
def validate_input(data: dict) -> None:
    """Validate input data."""
    if not isinstance(data.get('email'), str):
        raise ValueError("email must be a string")

    if '@' not in data['email']:
        raise ValueError("email must be a valid email address")

    age = data.get('age')
    if age is not None:
        if not isinstance(age, int) or age < 0:
            raise ValueError("age must be a non-negative integer")
```

## Error Handling

### Structured Errors

```python
def write_error(code: str, message: str, details: dict = None) -> None:
    """Write structured error response."""
    error = {
        "error": {
            "code": code,
            "message": message
        }
    }
    if details:
        error["error"]["details"] = details

    print(json.dumps(error))
```

### Common Error Codes

| Code | Description |
|------|-------------|
| `INVALID_INPUT` | Input failed validation |
| `MISSING_FIELD` | Required field not provided |
| `RATE_LIMITED` | Too many requests |
| `EXTERNAL_ERROR` | External service failed |
| `TIMEOUT` | Operation timed out |
| `INTERNAL_ERROR` | Unexpected error |

### Error Response Format

```json
{
  "error": {
    "code": "INVALID_INPUT",
    "message": "Email address is not valid",
    "details": {
      "field": "email",
      "value": "not-an-email",
      "expected": "valid email format"
    }
  }
}
```

## Working with External APIs

### HTTP Requests

```python
import json
import os
import urllib.request
import urllib.error


def fetch_api(url: str, api_key: str = None) -> dict:
    """Make HTTP GET request to external API."""
    headers = {"Content-Type": "application/json"}
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"

    req = urllib.request.Request(url, headers=headers)

    try:
        with urllib.request.urlopen(req, timeout=10) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as e:
        raise ValueError(f"API error: {e.code} {e.reason}")
    except urllib.error.URLError as e:
        raise ValueError(f"Network error: {e.reason}")


def main():
    data = read_input()

    api_key = os.environ.get('API_KEY')
    if not api_key:
        write_error("CONFIG_ERROR", "API_KEY not configured")
        return

    result = fetch_api(
        f"https://api.example.com/search?q={data['query']}",
        api_key
    )

    write_output(result)
```

### Declare Capabilities

```yaml
capabilities:
  network: outbound
  http: true
  env_vars:
    - API_KEY
```

## Testing Your Skill

### Local Testing

```bash
# Test with input
echo '{"query": "test"}' | python scripts/main.py

# Test with environment variable
SKILL_INPUT='{"query": "test"}' python scripts/main.py

# Test error handling
echo '{}' | python scripts/main.py  # Missing required field
echo 'invalid json' | python scripts/main.py  # Invalid JSON
```

### Validation

```bash
openskills validate ./my-skill
```

### Integration Test

```bash
# Start server
openskills serve --skills-dir . &

# Test via API
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "my-skill", "arguments": {"query": "test"}}'

# Stop server
pkill openskills
```

## Debugging

### Stderr for Debug Output

```python
import sys

def debug(msg: str) -> None:
    """Write debug message to stderr (not included in response)."""
    print(f"DEBUG: {msg}", file=sys.stderr)

def main():
    data = read_input()
    debug(f"Received input: {data}")

    result = process(data)
    debug(f"Produced result: {result}")

    write_output(result)
```

### Environment Information

```python
def log_environment():
    """Log environment for debugging."""
    debug(f"SKILL_NAME: {os.environ.get('SKILL_NAME')}")
    debug(f"SKILL_PATH: {os.environ.get('SKILL_PATH')}")
    debug(f"Working dir: {os.getcwd()}")
```
