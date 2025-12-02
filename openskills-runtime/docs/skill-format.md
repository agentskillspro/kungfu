# Skill Format

Every OpenSkills skill is a directory containing a `SKILL.md` file with YAML frontmatter. This format is fully compatible with Claude Skills.

## Directory Structure

### Minimal Skill (Instructions Only)
```
my-skill/
└── SKILL.md
```

### Script-Based Skill (Claude Skills Native)
```
my-skill/
├── SKILL.md
└── scripts/
    ├── main.py          # Primary script (first alphabetically)
    └── helper.sh        # Additional scripts
```

### WASM-Based Skill (OpenSkills Sandboxed)
```
my-skill/
├── SKILL.md
└── skill.wasm           # Compiled WebAssembly module
```

### Full Skill with Resources
```
my-skill/
├── SKILL.md             # Required: metadata + instructions
├── scripts/             # Optional: executable scripts
│   └── main.py
├── skill.wasm           # Optional: WASM module (ignored if scripts/ exists)
├── resources/           # Optional: additional files
│   ├── schema.json
│   └── templates/
└── docs/                # Optional: supplementary documentation
    └── REFERENCE.md
```

## SKILL.md Format

### Required Fields

Every SKILL.md must have YAML frontmatter with these fields:

```yaml
---
name: my-skill
description: What this skill does. Use when you need to...
---

# My Skill

Instructions and documentation...
```

#### name
- **Required**: Yes
- **Format**: Lowercase letters, numbers, and hyphens only
- **Length**: 1-64 characters
- **Examples**: `hello-world`, `data-analyzer`, `code-review-v2`

#### description
- **Required**: Yes
- **Purpose**: Describes what the skill does and when to use it
- **Length**: 1-1024 characters
- **Best Practice**: Start with an action verb, include trigger conditions

Good descriptions:
```yaml
description: Analyzes Python code for security vulnerabilities. Use when reviewing untrusted code or before deployment.
```

```yaml
description: Generates SQL queries from natural language. Use for database operations and data extraction tasks.
```

### Optional Fields (OpenSkills Extensions)

```yaml
---
name: my-skill
description: What this skill does

# Runtime configuration
runtime:
  type: wasm                    # wasm (default) - ignored for script skills
  module: skill.wasm            # WASM module path (default: skill.wasm)
  timeout_ms: 30000             # Execution timeout (default: 30000)
  max_memory_mb: 128            # Memory limit for WASM (default: 128)

# Capability permissions (WASM only)
capabilities:
  network: outbound             # none | outbound | full
  http: true                    # Enable HTTP host functions
  env_vars:                     # Allowed environment variables
    - API_KEY
    - DATABASE_URL

# Schema definitions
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
      items:
        type: string
---
```

### Field Reference

| Field | Required | Default | Description |
|-------|----------|---------|-------------|
| `name` | Yes | - | Skill identifier |
| `description` | Yes | - | Purpose and usage triggers |
| `runtime.type` | No | `wasm` | Runtime type (ignored for scripts) |
| `runtime.module` | No | `skill.wasm` | WASM module path |
| `runtime.timeout_ms` | No | `30000` | Execution timeout in milliseconds |
| `runtime.max_memory_mb` | No | `128` | Memory limit in megabytes |
| `capabilities.network` | No | `none` | Network access level |
| `capabilities.http` | No | `false` | Enable HTTP host functions |
| `capabilities.env_vars` | No | `[]` | Allowed environment variables |
| `input_schema` | No | - | JSON Schema for input validation |
| `output_schema` | No | - | JSON Schema for output documentation |

## Markdown Body

The markdown content after the frontmatter serves as instructions and documentation:

```yaml
---
name: code-analyzer
description: Analyzes code quality and suggests improvements
---

# Code Analyzer

Analyzes source code for quality issues, potential bugs, and improvement opportunities.

## Supported Languages

- Python
- JavaScript/TypeScript
- Rust
- Go

## Input Format

Send a JSON object with the code to analyze:

```json
{
  "code": "def hello():\n    print('world')",
  "language": "python"
}
```

## Output Format

Returns analysis results:

```json
{
  "issues": [...],
  "suggestions": [...],
  "score": 85
}
```

## Examples

### Analyzing Python Code
...
```

## Validation

Use the CLI to validate skill format:

```bash
openskills validate ./my-skill

# Output:
# ✓ SKILL.md found
# ✓ Valid YAML frontmatter
# ✓ Required fields present (name, description)
# ✓ Runtime type: script (scripts/main.py detected)
# ✓ Dependencies: python:requests, system:curl
```

## Best Practices

1. **Clear descriptions**: Include what the skill does AND when to use it
2. **Document inputs/outputs**: Use schemas or markdown examples
3. **Version in name**: Use `my-skill-v2` for breaking changes
4. **Single responsibility**: One skill = one capability
5. **Include examples**: Show real input/output pairs
