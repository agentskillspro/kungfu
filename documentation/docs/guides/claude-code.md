# Claude Code Integration

OpenSkills is fully compatible with Claude Code. This guide covers using skills in Claude Code and developing skills for both platforms.

## Claude Skills Compatibility

OpenSkills uses the same skill format as Claude Code:

| Feature | Claude Code | OpenSkills |
|---------|-------------|------------|
| SKILL.md format | ✓ | ✓ |
| YAML frontmatter | ✓ | ✓ |
| Python scripts | ✓ | ✓ |
| Bash scripts | ✓ | ✓ |
| WASM sandboxing | ✗ | ✓ (optional) |
| Input/output schemas | ✗ | ✓ (optional) |
| Capabilities | ✗ | ✓ (optional) |

## Using OpenSkills with Claude Code

### Local Skills

Place skills in your Claude Code project:

```
my-project/
├── .claude/
│   └── skills/
│       └── my-skill/
│           ├── SKILL.md
│           └── scripts/
│               └── main.py
└── src/
```

Claude Code discovers skills from:
- `.claude/skills/` in your project
- `~/.claude/skills/` in your home directory

### Skill Discovery

When chatting with Claude Code, it sees your skills:

```
You: What skills do you have?

Claude: I have access to these skills:
- my-skill: Does something useful
- another-skill: Does something else
```

### Using a Skill

```
You: Use my-skill to process this data: {"input": "hello"}

Claude: I'll use my-skill to process that.
[Skill executes]
Result: {"output": "processed: hello"}
```

## Writing Cross-Compatible Skills

### Minimal Format

For maximum compatibility, use only standard fields:

```yaml
---
name: my-skill
description: What this skill does. Use when you need to...
---

# My Skill

Instructions for using this skill...
```

This works in both Claude Code and OpenSkills.

### With OpenSkills Extensions

For OpenSkills features, add optional fields:

```yaml
---
name: my-skill
description: What this skill does.

# OpenSkills extensions (ignored by Claude Code)
runtime:
  timeout_ms: 30000

capabilities:
  network: outbound

input_schema:
  type: object
  properties:
    query:
      type: string
  required: [query]
---
```

Claude Code ignores unknown fields, so this is safe.

## Environment Variables

Both platforms set these variables:

| Variable | Description |
|----------|-------------|
| `SKILL_INPUT` | JSON input arguments |
| `SKILL_NAME` | Name of the skill |
| `SKILL_PATH` | Path to skill directory |

### Reading Input

```python
#!/usr/bin/env python3
import json
import os
import sys

# Works in both Claude Code and OpenSkills
input_json = os.environ.get('SKILL_INPUT')
if not input_json:
    input_json = sys.stdin.read()

data = json.loads(input_json) if input_json else {}
```

## Script Patterns

### Python Skill

```python
#!/usr/bin/env python3
"""Compatible with Claude Code and OpenSkills."""

import json
import os
import sys


def main():
    # Read input (both platforms)
    input_json = os.environ.get('SKILL_INPUT', sys.stdin.read())
    data = json.loads(input_json) if input_json else {}

    # Process
    result = {"processed": data.get("input", "default")}

    # Output JSON to stdout
    print(json.dumps(result))


if __name__ == '__main__':
    main()
```

### Bash Skill

```bash
#!/bin/bash
set -e

# Works in both Claude Code and OpenSkills
INPUT="${SKILL_INPUT:-$(cat)}"

# Parse with jq
VALUE=$(echo "$INPUT" | jq -r '.input // "default"')

# Output JSON
jq -n --arg result "processed: $VALUE" '{"result": $result}'
```

## File Structure

### Recommended Structure

```
my-skill/
├── SKILL.md           # Required: manifest + docs
├── scripts/
│   ├── main.py        # Primary entry point
│   └── helpers.py     # Supporting modules
└── resources/         # Optional: data files
    └── config.json
```

### Accessing Resources

```python
import os

# Get skill directory path
skill_path = os.environ.get('SKILL_PATH', os.path.dirname(__file__))

# Load resource file
config_path = os.path.join(skill_path, 'resources', 'config.json')
with open(config_path) as f:
    config = json.load(f)
```

## Testing Locally

### Test with OpenSkills CLI

```bash
# Validate
openskills validate ./my-skill

# Run
openskills run my-skill --input '{"query": "test"}'

# Serve
openskills serve --skills-dir ./my-skill
```

### Test for Claude Code

```bash
# Direct execution
echo '{"query": "test"}' | python my-skill/scripts/main.py

# With environment variable
SKILL_INPUT='{"query": "test"}' python my-skill/scripts/main.py
```

## Migrating Existing Skills

### From Claude Code to OpenSkills

1. **Copy the skill directory** - No changes needed for basic skills
2. **Add optional schemas** - For input validation
3. **Add capabilities** - For WASM sandboxing
4. **Test with OpenSkills** - `openskills validate && openskills run`

### From OpenSkills to Claude Code

1. **Remove WASM files** - Claude Code uses scripts only
2. **Ensure script entry point** - `scripts/main.py` or `scripts/main.sh`
3. **Test in Claude Code project** - Place in `.claude/skills/`

## Best Practices

### 1. Use Standard Fields First

```yaml
---
name: my-skill
description: Clear description for LLM discovery.
---
```

### 2. Add Extensions Progressively

```yaml
---
name: my-skill
description: Clear description.

# Add these when needed:
runtime:
  timeout_ms: 10000

input_schema:
  type: object
  properties:
    query: {type: string}
---
```

### 3. Handle Both Input Methods

```python
# Read from env var first, then stdin
input_json = os.environ.get('SKILL_INPUT') or sys.stdin.read()
```

### 4. Use Portable Dependencies

Prefer standard library when possible:

```python
# Good: stdlib
import json
import urllib.request

# Less portable: requires pip install
import requests
```

### 5. Document for LLMs

Write the SKILL.md body for an LLM reader:

```markdown
# My Skill

Use this skill when you need to process X.

## Usage

Provide a JSON object with these fields:
- `query` (required): What to search for
- `limit` (optional): Max results, default 10

## Example

Input: `{"query": "hello", "limit": 5}`
Output: `{"results": ["hello1", "hello2", ...]}`
```
