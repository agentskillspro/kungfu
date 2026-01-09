# Skill Directory Structure

This document describes the file layout for Agent Skills.

## Overview

A skill is a directory containing a `SKILL.md` file and optional supporting files.

```
my-skill/
├── SKILL.md           # Required: metadata + instructions
├── scripts/           # Optional: executable scripts
├── resources/         # Optional: reference files
├── docs/              # Optional: supplementary documentation
└── skill.wasm         # Optional: WASM module (OpenSkills)
```

---

## Required Files

### SKILL.md `[SPEC]`

The only required file. Contains YAML frontmatter and markdown instructions.

```markdown
---
name: my-skill
description: What this skill does
---

# My Skill

Instructions...
```

See [Skill Format](skill-format.md) for complete reference.

---

## Optional Directories

### scripts/ `[SPEC]`

Contains executable scripts (Python, Bash) for the skill.

```
my-skill/
├── SKILL.md
└── scripts/
    ├── main.py          # Primary script (alphabetically first)
    ├── helper.sh        # Helper scripts
    └── utils.py         # Utility modules
```

**Execution Order:**
- Scripts are sorted alphabetically
- First script (`main.py` before `utils.py`) is the entry point
- Scripts receive input via `SKILL_INPUT` environment variable

**Supported Languages:**
- Python (`.py`) - Executed with `python3`
- Bash (`.sh`, `.bash`) - Executed with `bash`

### resources/ `[SPEC]`

Static reference files accessible to the skill.

```
my-skill/
├── SKILL.md
└── resources/
    ├── schema.json      # JSON schemas
    ├── template.txt     # Templates
    └── data/
        └── config.yaml  # Configuration files
```

**Use Cases:**
- JSON/YAML schemas for validation
- Template files for generation
- Configuration data
- Reference documentation

### docs/ `[SPEC]`

Supplementary documentation beyond the SKILL.md content.

```
my-skill/
├── SKILL.md
└── docs/
    ├── REFERENCE.md     # Detailed API reference
    ├── EXAMPLES.md      # Usage examples
    └── CHANGELOG.md     # Version history
```

**Note:** The `REFERENCE.md` file has special significance for progressive disclosure (Level 3 content).

---

## OpenSkills Extensions

### skill.wasm `[OPENSKILLS]`

WebAssembly module for sandboxed execution.

```
my-skill/
├── SKILL.md
└── skill.wasm           # Compiled WASM module
```

**Priority:**
- If both `scripts/` and `skill.wasm` exist, `scripts/` takes priority
- WASM provides additional sandboxing not available with scripts

**Configuration:**
```yaml
runtime:
  type: wasm
  module: skill.wasm      # Can be customized
  timeout_ms: 30000
  max_memory_mb: 128
```

---

## Skill Types

### Instructions-Only Skill

Minimal skill with just documentation.

```
my-skill/
└── SKILL.md
```

**Use Cases:**
- Prompt templates
- Process documentation
- Reference guides

### Script-Based Skill `[SPEC]`

Standard Claude Skills format with executable scripts.

```
my-skill/
├── SKILL.md
└── scripts/
    └── main.py
```

**Use Cases:**
- Data processing
- API integrations
- File operations

### WASM-Based Skill `[OPENSKILLS]`

Sandboxed execution with WebAssembly.

```
my-skill/
├── SKILL.md
└── skill.wasm
```

**Use Cases:**
- Untrusted code execution
- Resource-limited environments
- Cross-platform portability

### Full-Featured Skill

Complete skill with all components.

```
my-skill/
├── SKILL.md             # Metadata + instructions
├── scripts/             # Executable scripts
│   ├── main.py
│   └── helpers/
│       └── utils.py
├── resources/           # Static reference files
│   ├── schema.json
│   └── templates/
│       └── output.jinja
├── docs/                # Additional documentation
│   ├── REFERENCE.md
│   └── EXAMPLES.md
└── tests/               # Test files (not part of spec)
    └── test_main.py
```

---

## Runtime Detection

OpenSkills automatically detects the runtime type:

1. **Check for `scripts/`** - If exists with `.py` or `.sh` files → Script runtime
2. **Check for `skill.wasm`** - If exists → WASM runtime
3. **Neither** → Instructions-only (no execution)

```rust
// From src/skill.rs:LoadedSkill::from_dir()
let runtime_type = if !scripts.is_empty() {
    RuntimeType::Script      // Claude Skills native
} else if wasm_bytes.is_some() {
    RuntimeType::Wasm        // OpenSkills sandboxed
} else {
    RuntimeType::None        // Instructions only
};
```

---

## Best Practices

1. **Keep it minimal** - Include only necessary files
2. **Use clear naming** - Descriptive filenames and directories
3. **Document dependencies** - List required packages in SKILL.md
4. **Version resources** - Use metadata.version for tracking
5. **Test locally** - Validate with `openskills validate`

---

## File Access

Scripts can access files relative to the skill directory:

```python
import os
import json

# Get skill directory
skill_path = os.environ.get('SKILL_PATH', '.')

# Read a resource file
with open(os.path.join(skill_path, 'resources', 'schema.json')) as f:
    schema = json.load(f)
```
