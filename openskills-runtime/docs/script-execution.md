# Script Execution

Script execution provides full Claude Skills compatibility. Python and Bash scripts run directly on the host system with full access to installed packages and system commands.

## How It Works

When a skill has a `scripts/` directory, OpenSkills:

1. Detects script files (`.py`, `.sh`)
2. Selects the primary script (first alphabetically)
3. Executes via `python3` or `bash`
4. Passes input as JSON via environment variable and stdin
5. Captures stdout as JSON output
6. Captures stderr as execution logs

```
┌─────────────────────────────────────────────────────────┐
│                    OpenSkills Runtime                    │
├─────────────────────────────────────────────────────────┤
│                                                          │
│   Input JSON ──┬──► SKILL_INPUT env var                 │
│                └──► stdin                                │
│                                                          │
│   ┌──────────────────────────────────────────────────┐  │
│   │              python3 / bash                       │  │
│   │                                                   │  │
│   │   scripts/main.py                                │  │
│   │                                                   │  │
│   └──────────────────────────────────────────────────┘  │
│                                                          │
│   stdout ──────► JSON output                            │
│   stderr ──────► Execution logs                         │
│                                                          │
└─────────────────────────────────────────────────────────┘
```

## Environment Variables

Scripts receive these environment variables:

| Variable | Description | Example |
|----------|-------------|---------|
| `SKILL_INPUT` | JSON string of input arguments | `{"name": "Alice"}` |
| `SKILL_NAME` | Name of the executing skill | `hello-python` |
| `SKILL_PATH` | Absolute path to skill directory | `/skills/hello-python` |

## Writing Python Scripts

### Basic Template

```python
#!/usr/bin/env python3
"""
My Skill - Description of what it does.
"""
import json
import os
import sys


def main():
    # Read input (prefer env var, fall back to stdin)
    input_json = os.environ.get('SKILL_INPUT')
    if not input_json:
        input_json = sys.stdin.read()

    # Parse input
    try:
        data = json.loads(input_json) if input_json else {}
    except json.JSONDecodeError as e:
        print(json.dumps({"error": f"Invalid JSON: {e}"}))
        sys.exit(1)

    # Process
    result = process(data)

    # Output JSON
    print(json.dumps(result))


def process(data):
    # Your logic here
    return {"status": "ok", "data": data}


if __name__ == '__main__':
    main()
```

### Using External Packages

```python
#!/usr/bin/env python3
import json
import os
import sys

# External packages (must be installed on host)
import requests
from bs4 import BeautifulSoup


def main():
    data = json.loads(os.environ.get('SKILL_INPUT', '{}'))

    url = data.get('url')
    if not url:
        print(json.dumps({"error": "URL required"}))
        sys.exit(1)

    # Fetch and parse
    response = requests.get(url, timeout=30)
    soup = BeautifulSoup(response.text, 'html.parser')

    print(json.dumps({
        "title": soup.title.string if soup.title else None,
        "status": response.status_code
    }))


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
        data = json.loads(os.environ.get('SKILL_INPUT', '{}'))
        result = process(data)
        print(json.dumps(result))
    except Exception as e:
        # Stderr goes to logs, stdout is the response
        print(f"Error: {e}", file=sys.stderr)
        print(traceback.format_exc(), file=sys.stderr)
        print(json.dumps({"error": str(e)}))
        sys.exit(1)


def process(data):
    # Your logic
    pass
```

## Writing Bash Scripts

### Basic Template

```bash
#!/usr/bin/env bash
set -euo pipefail

# Read input from environment variable
INPUT="${SKILL_INPUT:-"{}"}"

# Parse with jq
NAME=$(echo "$INPUT" | jq -r '.name // "World"')

# Output JSON
echo "{\"greeting\": \"Hello, $NAME!\"}"
```

### Using System Commands

```bash
#!/usr/bin/env bash
set -euo pipefail

INPUT="${SKILL_INPUT:-"{}"}"
FILE_PATH=$(echo "$INPUT" | jq -r '.path')

# Check file exists
if [[ ! -f "$FILE_PATH" ]]; then
    echo '{"error": "File not found"}'
    exit 1
fi

# Get file info
SIZE=$(stat -f%z "$FILE_PATH" 2>/dev/null || stat -c%s "$FILE_PATH")
LINES=$(wc -l < "$FILE_PATH")
MD5=$(md5sum "$FILE_PATH" | cut -d' ' -f1)

# Output JSON
cat <<EOF
{
    "path": "$FILE_PATH",
    "size_bytes": $SIZE,
    "lines": $LINES,
    "md5": "$MD5"
}
EOF
```

### Error Handling

```bash
#!/usr/bin/env bash
set -euo pipefail

# Trap errors
trap 'echo "{\"error\": \"Script failed at line $LINENO\"}" >&2; exit 1' ERR

INPUT="${SKILL_INPUT:-"{}"}"

# Validate required fields
if ! echo "$INPUT" | jq -e '.required_field' > /dev/null 2>&1; then
    echo '{"error": "required_field is missing"}'
    exit 1
fi

# Process...
echo '{"status": "ok"}'
```

## Dependency Detection

OpenSkills automatically detects dependencies from your scripts:

### Python Dependencies
Parses `import` and `from ... import` statements:
```python
import requests           # Detected: python:requests
from bs4 import ...       # Detected: python:bs4
import json               # Ignored (stdlib)
```

### Bash Dependencies
Parses command invocations:
```bash
curl https://...          # Detected: system:curl
jq '.name'                # Detected: system:jq
echo "hello"              # Ignored (builtin)
```

View detected dependencies:
```bash
openskills info my-skill

# Output:
# Name: my-skill
# Type: script
# Dependencies:
#   ✓ python:requests (installed)
#   ✗ python:pandas (missing)
#   ✓ system:curl (available)
```

## Timeouts

Scripts have a configurable timeout (default: 30 seconds):

```bash
# Server-wide default
openskills serve --timeout 60000

# Per-request override
curl -X POST http://localhost:8400/v1/skills/execute \
  -d '{
    "skill_name": "long-running-task",
    "arguments": {...},
    "limits": {"timeout_ms": 120000}
  }'
```

If a script exceeds the timeout, it's killed and returns:
```json
{
  "status": "error",
  "error": "Script execution timed out after 30000ms"
}
```

## Working Directory

Scripts execute with `cwd` set to the skill directory:

```
my-skill/
├── SKILL.md
├── scripts/
│   └── main.py         # cwd is ../my-skill/
├── data/
│   └── config.json     # Accessible as ./data/config.json
└── templates/
    └── email.html      # Accessible as ./templates/email.html
```

```python
# In scripts/main.py
import json
from pathlib import Path

# Read relative to skill directory
config = json.loads(Path('./data/config.json').read_text())
template = Path('./templates/email.html').read_text()
```

## Security Considerations

Script mode runs with **full host access**. Only use for:
- Trusted, locally-developed skills
- Development and testing
- Skills requiring host-specific tools

For untrusted skills, use [WASM Execution](wasm-execution.md) instead.
