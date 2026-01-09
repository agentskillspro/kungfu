# SKILL.md Format Reference

This document describes the SKILL.md file format, which is the core of every Agent Skill.

## Overview

A skill is defined by a `SKILL.md` file containing:
1. **YAML frontmatter** - Metadata between `---` delimiters
2. **Markdown body** - Instructions and documentation

```markdown
---
name: my-skill
description: What this skill does
---

# My Skill

Instructions for the AI agent...
```

---

## Required Fields `[SPEC]`

These fields are required by the Agent Skills specification.

### name

**Type:** `string` (1-64 characters)

The unique identifier for this skill.

**Constraints:**
- Lowercase letters, numbers, and hyphens only (`[a-z0-9-]`)
- Cannot start or end with a hyphen
- Cannot contain consecutive hyphens (`--`)
- Cannot contain reserved words: `anthropic`, `claude`
- Cannot contain XML tags (`<tag>` or `</tag>`)

**Examples:**
```yaml
name: hello-world          # Good
name: data-analyzer-v2     # Good
name: HelloWorld           # Bad - uppercase
name: my--skill            # Bad - consecutive hyphens
name: -my-skill            # Bad - starts with hyphen
```

### description

**Type:** `string` (1-1024 characters)

Describes what the skill does and when to use it.

**Best Practices:**
- Start with an action verb
- Include trigger conditions ("Use when...")
- Mention key capabilities
- Cannot contain XML tags

**Examples:**
```yaml
# Good - clear and actionable
description: Analyzes Python code for security vulnerabilities. Use when reviewing untrusted code or before deployment.

# Good - includes trigger conditions
description: Generates SQL queries from natural language. Use for database operations and data extraction tasks.

# Bad - too vague
description: A useful tool.
```

---

## Optional Fields `[SPEC]`

These fields are optional per the Agent Skills specification.

### license

**Type:** `string`

License name or reference to a bundled license file.

```yaml
license: Apache-2.0
license: MIT
license: See LICENSE file
```

### compatibility

**Type:** `string` (max 500 characters)

Environment requirements or compatibility notes.

```yaml
compatibility: Designed for Claude Code
compatibility: Requires network access for API calls
compatibility: Works offline with local models
```

### metadata

**Type:** `object` (key-value map)

Arbitrary metadata for additional properties.

```yaml
metadata:
  author: example-org
  version: "1.0.0"
  category: development
  tags: "python, security, code-analysis"
```

### allowed-tools `[EXPERIMENTAL]`

**Type:** `string` (space-delimited)

Pre-approved tools list for the skill. Support varies by agent implementation.

```yaml
allowed-tools: Bash(git:*) Bash(jq:*) Read
allowed-tools: Read Write Glob
```

---

## OpenSkills Extensions `[OPENSKILLS]`

These fields are OpenSkills-specific extensions beyond the Agent Skills spec.

### runtime

Runtime configuration for skill execution.

```yaml
runtime:
  type: wasm                    # wasm (default) or script
  module: skill.wasm            # WASM module path
  timeout_ms: 30000             # Execution timeout (default: 30000)
  max_memory_mb: 128            # Memory limit (default: 128)
```

### capabilities

Capability permissions for WASM skills.

```yaml
capabilities:
  network: outbound             # none | outbound | full
  http: true                    # Enable HTTP host functions
  env_vars:                     # Allowed environment variables
    - API_KEY
    - DATABASE_URL
```

### input_schema

JSON Schema for input validation.

```yaml
input_schema:
  type: object
  properties:
    query:
      type: string
      description: The search query
  required: [query]
```

### output_schema

JSON Schema for output documentation.

```yaml
output_schema:
  type: object
  properties:
    results:
      type: array
      items:
        type: string
```

---

## Complete Example

```yaml
---
# Required fields [SPEC]
name: code-analyzer
description: Analyzes source code for quality issues and security vulnerabilities. Use when reviewing code before commits or deployments.

# Optional fields [SPEC]
license: MIT
compatibility: Requires Python 3.9+ for script execution
metadata:
  author: openskills
  version: "1.2.0"
  category: development
allowed-tools: Read Glob

# OpenSkills extensions [OPENSKILLS]
runtime:
  type: script
  timeout_ms: 60000

input_schema:
  type: object
  properties:
    code:
      type: string
      description: Source code to analyze
    language:
      type: string
      enum: [python, javascript, rust, go]
  required: [code, language]

output_schema:
  type: object
  properties:
    issues:
      type: array
    score:
      type: integer
      minimum: 0
      maximum: 100
---

# Code Analyzer

Analyzes source code for quality issues, potential bugs, and security vulnerabilities.

## Supported Languages

- Python
- JavaScript/TypeScript
- Rust
- Go

## Usage

Send a JSON object with the code to analyze:

```json
{
  "code": "def hello():\n    print('world')",
  "language": "python"
}
```

## Output

Returns analysis results:

```json
{
  "issues": [
    {"line": 1, "severity": "warning", "message": "Missing docstring"}
  ],
  "score": 85
}
```
```

---

## Validation

Use the OpenSkills CLI to validate skill format:

```bash
openskills validate ./my-skill

# Output:
# [OK] SKILL.md found
# [OK] Valid YAML frontmatter
# [OK] Required fields present (name, description)
# [OK] Name validation passed
# [OK] Description validation passed
# [OK] Runtime type: script (scripts/main.py detected)
```
