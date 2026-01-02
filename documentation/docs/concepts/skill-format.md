# Skill Format

Complete reference for the SKILL.md format and directory structure.

## Directory Structure

### Minimal Skill

```
my-skill/
└── SKILL.md
```

### Script-Based Skill

```
my-skill/
├── SKILL.md
└── scripts/
    └── main.py          # or main.sh
```

### WASM-Based Skill

```
my-skill/
├── SKILL.md
└── skill.wasm
```

### Full Structure

```
my-skill/
├── SKILL.md             # Required: manifest + docs
├── scripts/             # Script execution
│   ├── main.py          # Primary entry point
│   └── helpers.py       # Supporting modules
├── skill.wasm           # WASM execution
├── resources/           # Static data files
│   ├── templates.json
│   └── config.yaml
└── tests/               # Test files (not executed)
    └── test_skill.py
```

## SKILL.md Format

### Basic Structure

```yaml
---
# YAML frontmatter (required)
name: skill-name
description: What this skill does. Use when you need to...
---

# Markdown body (required)

Instructions and documentation for the skill.
```

### Complete Field Reference

```yaml
---
# ============================================
# REQUIRED FIELDS (Claude Skills Standard)
# ============================================

name: my-skill-name
# Unique identifier for the skill
# Rules:
#   - Lowercase letters, numbers, hyphens only
#   - 1-64 characters
#   - Must start with a letter
#   - Reserved prefixes: anthropic-, claude-, openai-, test-, _

description: |
  Brief description of what this skill does.
  Use when you need to accomplish X.
# Shown in skill catalog for discovery
# Max 1024 characters

# ============================================
# OPTIONAL FIELDS (OpenSkills Extensions)
# ============================================

# Runtime Configuration
runtime:
  type: wasm                 # "wasm" or "script" (auto-detected if omitted)
  module: skill.wasm         # WASM module path (default: skill.wasm)
  entry_point: main.py       # Script entry point (default: main.py or main.sh)
  timeout_ms: 30000          # Execution timeout (default: 30000)
  max_memory_mb: 128         # Memory limit in MB (default: 128)
  max_fuel: 10000000         # CPU instruction limit for WASM

# Capability Requirements
capabilities:
  network: none              # none | outbound | full
  http: false                # Enable HTTP host functions
  filesystem: false          # Enable filesystem access (script only)
  env_vars:                  # Allowed environment variables
    - API_KEY
    - CONFIG_PATH

# Input Schema (JSON Schema)
input_schema:
  type: object
  properties:
    message:
      type: string
      description: The input message
      maxLength: 10000
    options:
      type: object
      properties:
        verbose:
          type: boolean
          default: false
  required:
    - message

# Output Schema (JSON Schema)
output_schema:
  type: object
  properties:
    result:
      type: string
    metadata:
      type: object

# Metadata
metadata:
  version: 1.0.0
  author: Your Name
  license: MIT
  homepage: https://github.com/you/skill
  tags:
    - utility
    - text-processing
---
```

## Field Details

### name

The unique identifier for your skill.

| Rule | Example |
|------|---------|
| Lowercase only | `my-skill` ✓ / `My-Skill` ✗ |
| Letters, numbers, hyphens | `skill-v2` ✓ / `skill_v2` ✗ |
| Start with letter | `skill1` ✓ / `1skill` ✗ |
| 1-64 characters | `a` ✓ / (65+ chars) ✗ |

Reserved prefixes that cannot be used:

- `anthropic-`
- `claude-`
- `openai-`
- `test-`
- `_` (underscore prefix)

### description

A clear, concise description shown in the skill catalog.

!!! tip "Writing Good Descriptions"
    Include:

    - What the skill does
    - When to use it
    - Key capabilities

    ```yaml
    description: |
      Converts PDF documents to plain text.
      Use when you need to extract text content from PDF files.
      Supports multi-page documents and handles images gracefully.
    ```

### runtime

Controls execution behavior:

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `type` | string | auto | `wasm` or `script` |
| `module` | string | `skill.wasm` | WASM module path |
| `entry_point` | string | `main.py` | Script entry point |
| `timeout_ms` | integer | 30000 | Max execution time |
| `max_memory_mb` | integer | 128 | Memory limit |
| `max_fuel` | integer | 10000000 | CPU limit (WASM) |

### capabilities

Security permissions the skill requires:

| Capability | Values | Description |
|------------|--------|-------------|
| `network` | `none`, `outbound`, `full` | Network access level |
| `http` | boolean | HTTP host functions |
| `filesystem` | boolean | File system access |
| `env_vars` | string[] | Allowed env vars |

### input_schema / output_schema

JSON Schema for validation:

```yaml
input_schema:
  type: object
  properties:
    text:
      type: string
      minLength: 1
      maxLength: 100000
    format:
      type: string
      enum: [plain, html, markdown]
      default: plain
  required:
    - text
  additionalProperties: false
```

## Markdown Body

The markdown body provides instructions for the LLM.

### Recommended Sections

```markdown
# Skill Name

Brief overview of what the skill does.

## Usage

How to use this skill with example inputs.

## Parameters

Detailed description of each input parameter.

## Examples

### Example 1: Basic Usage

```json
{"input": "example"}
```

### Example 2: Advanced Options

```json
{"input": "example", "options": {"verbose": true}}
```

## Notes

Important considerations, limitations, or tips.

## Error Handling

Common errors and how to resolve them.
```

## Execution Detection

The runtime auto-detects execution mode:

| Condition | Mode |
|-----------|------|
| `scripts/` directory exists | Script mode |
| `skill.wasm` file exists | WASM mode |
| Neither exists | Read-only (no execution) |
| Both exist | WASM takes precedence |

Override with explicit `runtime.type`:

```yaml
runtime:
  type: script  # Force script mode even if skill.wasm exists
```
