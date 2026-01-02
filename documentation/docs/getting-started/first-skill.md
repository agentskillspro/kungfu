# Your First Skill

Learn to create a skill from scratch. We'll build a simple "word counter" skill.

## Skill Structure

Every skill needs at minimum:

```
my-skill/
└── SKILL.md    # Required: manifest + instructions
```

For executable skills, add scripts or WASM:

```
my-skill/
├── SKILL.md           # Manifest and documentation
└── scripts/           # Python or Bash scripts
    └── main.py
```

## Step 1: Create the Directory

```bash
mkdir -p ~/.openskills/skills/word-counter/scripts
cd ~/.openskills/skills/word-counter
```

## Step 2: Write the SKILL.md

Create `SKILL.md` with YAML frontmatter:

```yaml
---
name: word-counter
description: Counts words, characters, and lines in text. Use when you need to analyze text length or get document statistics.
---

# Word Counter

A simple utility skill that analyzes text and returns word, character, and line counts.

## Usage

Provide text to analyze:

```json
{
  "text": "Hello world.\nThis is a test."
}
```

## Output

Returns statistics about the input text:

```json
{
  "words": 6,
  "characters": 29,
  "lines": 2
}
```

## Notes

- Words are split by whitespace
- Empty lines are counted
- Leading/trailing whitespace is trimmed before counting
```

## Step 3: Write the Script

Create `scripts/main.py`:

```python
#!/usr/bin/env python3
"""Word counter skill - counts words, characters, and lines in text."""

import json
import os
import sys


def count_text(text: str) -> dict:
    """Analyze text and return statistics."""
    text = text.strip()

    if not text:
        return {
            "words": 0,
            "characters": 0,
            "lines": 0
        }

    lines = text.split('\n')
    words = text.split()

    return {
        "words": len(words),
        "characters": len(text),
        "lines": len(lines)
    }


def main():
    # Read input from SKILL_INPUT env var or stdin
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

    text = data.get('text', '')

    if not isinstance(text, str):
        print(json.dumps({"error": "text must be a string"}))
        sys.exit(1)

    result = count_text(text)
    print(json.dumps(result))


if __name__ == '__main__':
    main()
```

Make it executable:

```bash
chmod +x scripts/main.py
```

## Step 4: Validate the Skill

```bash
openskills validate ~/.openskills/skills/word-counter
```

Expected output:

```
Validating: word-counter
✓ SKILL.md found
✓ Valid YAML frontmatter
✓ Required fields present (name, description)
✓ Script entry point found: scripts/main.py
✓ Python syntax valid

Skill is valid!
```

## Step 5: Test the Skill

Run it directly:

```bash
openskills run word-counter --input '{"text": "Hello world.\nThis is a test."}'
```

Output:

```json
{
  "words": 6,
  "characters": 29,
  "lines": 2
}
```

Or via the API:

```bash
# Make sure the server is running
openskills serve --skills-dir ~/.openskills/skills &

# Execute via API
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{
    "skill_name": "word-counter",
    "arguments": {"text": "Count these words please"}
  }'
```

## Adding Input Validation

Enhance your SKILL.md with JSON Schema for input validation:

```yaml
---
name: word-counter
description: Counts words, characters, and lines in text.

input_schema:
  type: object
  properties:
    text:
      type: string
      description: The text to analyze
      maxLength: 1000000
  required:
    - text

output_schema:
  type: object
  properties:
    words:
      type: integer
      description: Number of words
    characters:
      type: integer
      description: Number of characters
    lines:
      type: integer
      description: Number of lines
---
```

The runtime will validate input before execution and reject invalid requests.

## Bash Alternative

You can also write skills in Bash. Create `scripts/main.sh`:

```bash
#!/bin/bash
# Word counter in Bash

# Read input
INPUT="${SKILL_INPUT:-$(cat)}"

# Extract text field using jq
TEXT=$(echo "$INPUT" | jq -r '.text // ""')

if [ -z "$TEXT" ]; then
    echo '{"words": 0, "characters": 0, "lines": 0}'
    exit 0
fi

# Count statistics
WORDS=$(echo "$TEXT" | wc -w | tr -d ' ')
CHARS=$(echo -n "$TEXT" | wc -c | tr -d ' ')
LINES=$(echo "$TEXT" | wc -l | tr -d ' ')

# Output JSON
echo "{\"words\": $WORDS, \"characters\": $CHARS, \"lines\": $LINES}"
```

!!! note
    Bash skills require `jq` for JSON parsing. The runtime will detect this dependency.

## Next Steps

- [Skill Format Reference](../concepts/skill-format.md) - Complete SKILL.md specification
- [Best Practices](../guides/best-practices.md) - Write production-quality skills
- [Publish to Registry](../registry/publishing.md) - Share your skill with others
