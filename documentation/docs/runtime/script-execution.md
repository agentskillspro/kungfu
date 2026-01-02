# Script Execution

Script mode runs Python and Bash scripts directly on the host system, providing full Claude Skills compatibility.

## Overview

Script execution works exactly like Claude Code - your Python and Bash scripts run natively with full access to the system.

```
┌──────────────────┐     ┌──────────────────┐     ┌──────────────────┐
│   OpenSkills     │────▶│  Python/Bash     │────▶│    stdout        │
│    Runtime       │     │    Process       │     │   (JSON)         │
└──────────────────┘     └──────────────────┘     └──────────────────┘
```

## Directory Structure

```
my-skill/
├── SKILL.md
└── scripts/
    ├── main.py         # Primary entry point (or main.sh)
    ├── helpers.py      # Supporting modules
    └── utils.py
```

The runtime looks for:

1. `scripts/main.py` (Python)
2. `scripts/main.sh` (Bash)

## Input/Output Protocol

### Input

Scripts receive input via:

1. **Environment variable** `SKILL_INPUT` - JSON string
2. **stdin** - Same JSON string (fallback)

### Output

Scripts must write JSON to **stdout**.

### Environment Variables

| Variable | Description | Example |
|----------|-------------|---------|
| `SKILL_INPUT` | JSON input arguments | `{"message": "hello"}` |
| `SKILL_NAME` | Skill name | `my-skill` |
| `SKILL_PATH` | Absolute skill path | `/home/user/.openskills/skills/my-skill` |

## Python Skills

### Basic Template

```python
#!/usr/bin/env python3
"""My skill description."""

import json
import os
import sys


def main():
    # Read input
    input_json = os.environ.get('SKILL_INPUT')
    if not input_json:
        input_json = sys.stdin.read()

    if not input_json:
        print(json.dumps({"error": "No input provided"}))
        sys.exit(1)

    try:
        data = json.loads(input_json)
    except json.JSONDecodeError as e:
        print(json.dumps({"error": f"Invalid JSON: {e}"}))
        sys.exit(1)

    # Process
    result = process(data)

    # Output
    print(json.dumps(result))


def process(data: dict) -> dict:
    """Your skill logic here."""
    message = data.get('message', 'Hello')
    return {
        "response": f"Processed: {message}",
        "success": True
    }


if __name__ == '__main__':
    main()
```

### With Dependencies

```python
#!/usr/bin/env python3
"""Skill that uses external packages."""

import json
import os
import sys

# External dependencies
import requests
import pandas as pd


def main():
    input_json = os.environ.get('SKILL_INPUT', sys.stdin.read())
    data = json.loads(input_json)

    # Use requests
    response = requests.get(data['url'])

    # Use pandas
    df = pd.DataFrame(response.json())

    result = {
        "rows": len(df),
        "columns": list(df.columns)
    }
    print(json.dumps(result))


if __name__ == '__main__':
    main()
```

### Error Handling

```python
#!/usr/bin/env python3
import json
import os
import sys
import traceback


def main():
    try:
        input_json = os.environ.get('SKILL_INPUT', sys.stdin.read())
        data = json.loads(input_json)
        result = process(data)
        print(json.dumps(result))

    except json.JSONDecodeError as e:
        error_response(f"Invalid JSON input: {e}", code="INVALID_INPUT")
        sys.exit(1)

    except KeyError as e:
        error_response(f"Missing required field: {e}", code="MISSING_FIELD")
        sys.exit(1)

    except Exception as e:
        error_response(f"Unexpected error: {e}", code="INTERNAL_ERROR")
        sys.exit(1)


def error_response(message: str, code: str = "ERROR"):
    """Output a structured error response."""
    print(json.dumps({
        "error": {
            "code": code,
            "message": message
        }
    }))


def process(data: dict) -> dict:
    # Your logic
    pass


if __name__ == '__main__':
    main()
```

## Bash Skills

### Basic Template

```bash
#!/bin/bash
set -e

# Read input from env or stdin
INPUT="${SKILL_INPUT:-$(cat)}"

# Parse with jq
MESSAGE=$(echo "$INPUT" | jq -r '.message // "Hello"')

# Process
RESULT="Processed: $MESSAGE"

# Output JSON
jq -n --arg result "$RESULT" '{"response": $result, "success": true}'
```

### With Error Handling

```bash
#!/bin/bash
set -eo pipefail

# Error handler
error_exit() {
    local code="$1"
    local message="$2"
    jq -n --arg code "$code" --arg msg "$message" \
        '{"error": {"code": $code, "message": $msg}}'
    exit 1
}

# Read input
INPUT="${SKILL_INPUT:-$(cat)}"

# Validate input
if [ -z "$INPUT" ]; then
    error_exit "NO_INPUT" "No input provided"
fi

# Parse JSON
if ! MESSAGE=$(echo "$INPUT" | jq -r '.message' 2>/dev/null); then
    error_exit "INVALID_JSON" "Failed to parse input JSON"
fi

if [ "$MESSAGE" = "null" ]; then
    error_exit "MISSING_FIELD" "Field 'message' is required"
fi

# Process
RESULT="Processed: $MESSAGE"

# Output
jq -n --arg result "$RESULT" '{"response": $result, "success": true}'
```

### Using External Commands

```bash
#!/bin/bash
set -e

INPUT="${SKILL_INPUT:-$(cat)}"

# Extract fields
URL=$(echo "$INPUT" | jq -r '.url')
OUTPUT_FILE=$(echo "$INPUT" | jq -r '.output // "/tmp/download"')

# Use curl to download
if curl -sSL "$URL" -o "$OUTPUT_FILE"; then
    SIZE=$(stat -f%z "$OUTPUT_FILE" 2>/dev/null || stat -c%s "$OUTPUT_FILE")
    jq -n --arg path "$OUTPUT_FILE" --argjson size "$SIZE" \
        '{"path": $path, "size": $size, "success": true}'
else
    jq -n '{"error": "Download failed", "success": false}'
fi
```

## Dependency Detection

The runtime automatically detects dependencies:

```bash
openskills info my-skill
```

Output:

```
Skill: my-skill
Execution Mode: script

Dependencies detected:
  Python packages:
    - requests (from: import requests)
    - pandas (from: import pandas as pd)
    - numpy (from: from numpy import array)

  System commands:
    - jq (used in bash script)
    - curl (used in bash script)
```

## Resource Limits

Script execution respects:

```yaml
runtime:
  timeout_ms: 30000    # Script killed after 30s
```

Memory and CPU are not limited in script mode (unlike WASM).

## Security Considerations

!!! warning "Scripts Run with Full Privileges"
    Script mode provides no sandboxing. Scripts can:

    - Access the filesystem
    - Make network requests
    - Read environment variables
    - Execute system commands

Only run trusted scripts in script mode.

### Best Practices

1. **Validate input** - Check all fields before use
2. **Avoid shell injection** - Use `jq` instead of string interpolation
3. **Limit network access** - Only connect to expected endpoints
4. **Don't leak secrets** - Avoid printing sensitive data

## Debugging

### Verbose Output

```python
import sys

def debug(msg):
    print(msg, file=sys.stderr)

debug("Starting skill...")
debug(f"Input: {data}")
```

stderr output appears in runtime logs but not in the response.

### Test Locally

```bash
# Test Python skill
echo '{"message": "test"}' | python scripts/main.py

# Test Bash skill
echo '{"message": "test"}' | bash scripts/main.sh

# Or with environment variable
SKILL_INPUT='{"message": "test"}' python scripts/main.py
```
