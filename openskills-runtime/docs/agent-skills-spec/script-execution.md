# Script Execution

This document describes how scripts are executed in OpenSkills, fully compatible with Claude Skills.

## Overview `[SPEC]`

Scripts in the `scripts/` directory are executed using the system's Python or Bash interpreter. This provides full Claude Skills compatibility.

---

## Environment Variables

### SKILL_INPUT `[SPEC]`

JSON-encoded input arguments passed to the script.

```bash
# Example value
SKILL_INPUT='{"message": "hello", "count": 5}'
```

**Python Usage:**
```python
import os
import json

# Read input from environment
input_json = os.environ.get('SKILL_INPUT', '{}')
args = json.loads(input_json)

message = args.get('message', '')
count = args.get('count', 1)
```

**Bash Usage:**
```bash
#!/bin/bash

# Read input using jq
message=$(echo "$SKILL_INPUT" | jq -r '.message')
count=$(echo "$SKILL_INPUT" | jq -r '.count')

echo "Message: $message, Count: $count"
```

### SKILL_NAME `[OPENSKILLS]`

The name of the skill being executed.

```python
skill_name = os.environ.get('SKILL_NAME', 'unknown')
```

### SKILL_PATH `[OPENSKILLS]`

Absolute path to the skill directory.

```python
import os

skill_path = os.environ.get('SKILL_PATH', '.')
resource_file = os.path.join(skill_path, 'resources', 'data.json')
```

---

## Input Methods

Scripts receive input through multiple channels:

### 1. Environment Variable (Recommended)

```python
import os
import json

input_data = json.loads(os.environ.get('SKILL_INPUT', '{}'))
```

### 2. Standard Input

```python
import sys
import json

input_data = json.load(sys.stdin)
```

### 3. Combined Approach

```python
import os
import sys
import json

# Try environment variable first, then stdin
input_json = os.environ.get('SKILL_INPUT')
if input_json:
    input_data = json.loads(input_json)
else:
    input_data = json.load(sys.stdin)
```

---

## Output Format

Scripts should output JSON to stdout.

### Success Response

```python
import json

result = {
    "greeting": "Hello, World!",
    "timestamp": "2025-01-09T12:00:00Z"
}

print(json.dumps(result))
```

### Error Response

Exit with non-zero status and write error to stderr:

```python
import sys

print("Error: Invalid input", file=sys.stderr)
sys.exit(1)
```

### Non-JSON Output

If output is not valid JSON, it's wrapped automatically:

```python
# Script outputs plain text
print("Hello, World!")

# OpenSkills returns:
# {"output": "Hello, World!"}
```

---

## Script Selection

### Entry Point Selection

The first script (alphabetically) in `scripts/` is the entry point:

```
scripts/
├── main.py          # Executed first (alphabetically)
├── helper.sh        # Not executed directly
└── utils.py         # Not executed directly
```

**Naming Convention:**
- Use `main.py` or `main.sh` as the primary script
- Helper modules can be imported by the main script

### Language Detection

Script type is determined by file extension:

| Extension | Interpreter | Command |
|-----------|-------------|---------|
| `.py` | Python 3 | `python3 script.py` |
| `.sh` | Bash | `bash script.sh` |
| `.bash` | Bash | `bash script.bash` |

---

## Working Directory

Scripts run with the skill directory as the working directory:

```python
import os

# Current directory is the skill directory
print(os.getcwd())  # /path/to/skills/my-skill

# Access files relative to skill
with open('resources/data.json') as f:
    data = json.load(f)
```

---

## Timeouts

Scripts have a configurable timeout (default: 30 seconds).

### Configuration

```yaml
runtime:
  timeout_ms: 60000  # 60 seconds
```

### Timeout Behavior

- Script is terminated if it exceeds the timeout
- Partial output is discarded
- Error response is returned:

```json
{
  "status": "error",
  "error": "Script execution timed out after 60000ms"
}
```

---

## Dependency Detection `[OPENSKILLS]`

OpenSkills automatically detects script dependencies.

### Python Imports

```python
import requests          # Detected: python:requests
from pandas import DataFrame  # Detected: python:pandas
import numpy as np       # Detected: python:numpy
```

### System Commands (Bash)

```bash
curl -s https://api.example.com  # Detected: system:curl
jq '.data'                       # Detected: system:jq
git status                       # Detected: system:git
```

### Checking Dependencies

```bash
openskills validate ./my-skill

# Output includes:
# Dependencies: python:requests, python:pandas, system:curl
```

---

## Complete Example

### Python Script

```python
#!/usr/bin/env python3
"""
my-skill/scripts/main.py
Processes input and returns a greeting.
"""

import os
import json
from datetime import datetime

def main():
    # Read input
    input_json = os.environ.get('SKILL_INPUT', '{}')
    args = json.loads(input_json)

    # Extract parameters
    name = args.get('name', 'World')

    # Process
    greeting = f"Hello, {name}!"
    timestamp = datetime.utcnow().isoformat() + 'Z'

    # Output JSON
    result = {
        "greeting": greeting,
        "timestamp": timestamp
    }
    print(json.dumps(result))

if __name__ == '__main__':
    main()
```

### Bash Script

```bash
#!/bin/bash
# my-skill/scripts/main.sh
# Echoes input message with metadata.

set -e

# Read input
MESSAGE=$(echo "$SKILL_INPUT" | jq -r '.message // "Hello"')

# Process
TIMESTAMP=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

# Output JSON
cat << EOF
{
  "echo": "$MESSAGE",
  "timestamp": "$TIMESTAMP",
  "skill": "$SKILL_NAME"
}
EOF
```

---

## Error Handling

### Python

```python
import sys
import json

try:
    # Your code here
    result = process_input()
    print(json.dumps(result))
except ValueError as e:
    print(f"Validation error: {e}", file=sys.stderr)
    sys.exit(1)
except Exception as e:
    print(f"Unexpected error: {e}", file=sys.stderr)
    sys.exit(2)
```

### Bash

```bash
#!/bin/bash
set -e  # Exit on error

# Validate input
if [ -z "$SKILL_INPUT" ]; then
    echo "Error: SKILL_INPUT not provided" >&2
    exit 1
fi

# Process with error handling
if ! result=$(process_data); then
    echo "Error: Processing failed" >&2
    exit 2
fi

echo "$result"
```

---

## Compatibility Notes

### Claude Skills Compatibility

OpenSkills script execution is fully compatible with Claude Skills:

- Same `SKILL_INPUT` environment variable
- Same working directory behavior
- Same JSON output parsing
- Same timeout handling

### Differences from Claude

| Feature | Claude | OpenSkills |
|---------|--------|------------|
| `SKILL_INPUT` | Environment variable | Environment variable |
| `SKILL_NAME` | Not provided | Provided |
| `SKILL_PATH` | Not provided | Provided |
| Dependency detection | Manual | Automatic |
