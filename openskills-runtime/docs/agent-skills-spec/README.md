# Agent Skills Specification Compliance

OpenSkills implements the **Agent Skills** open standard ([agentskills.io](https://agentskills.io)).

## Compliance Status: 100%

OpenSkills is fully compatible with skills created for Claude, Gemini CLI, Cursor, VS Code, OpenCode, GitHub Copilot, and other Agent Skills-compatible tools.

### Specification Compliance Matrix

| Requirement | Spec | OpenSkills | Implementation |
|-------------|------|------------|----------------|
| **SKILL.md format** | Required | `[SPEC]` | `src/skill.rs:parse_frontmatter()` |
| **name field** | Required | `[SPEC]` | 1-64 chars, lowercase + hyphens |
| **description field** | Required | `[SPEC]` | 1-1024 chars |
| **license field** | Optional | `[SPEC]` | `SkillManifest.license` |
| **compatibility field** | Optional | `[SPEC]` | Max 500 chars |
| **metadata field** | Optional | `[SPEC]` | Key-value map |
| **allowed-tools field** | Experimental | `[SPEC]` | Space-delimited string |
| **scripts/ directory** | Recommended | `[SPEC]` | Python/Bash execution |
| **resources/ directory** | Optional | `[SPEC]` | Static files |
| **Progressive disclosure** | Required | `[SPEC]` | Level 1/2/3 API |
| **XML prompt format** | Recommended | `[SPEC]` | `GET /v1/skills/prompt-xml` |

### OpenSkills Extensions

| Feature | Status | Description |
|---------|--------|-------------|
| **WASM sandboxing** | `[OPENSKILLS]` | Secure isolated execution with Wasmtime |
| **Resource limits** | `[OPENSKILLS]` | CPU fuel, memory, timeout controls |
| **Dual runtime** | `[OPENSKILLS]` | Both scripts/ and WASM supported |
| **Multi-provider** | `[OPENSKILLS]` | Works with any OpenAI-compatible API |
| **Hot reload** | `[OPENSKILLS]` | Auto-reload on file change |
| **Version management** | `[OPENSKILLS]` | Epoch timestamp versioning |
| **Container persistence** | `[OPENSKILLS]` | Stateful multi-turn workflows |

## Documentation

| Document | Description |
|----------|-------------|
| [Skill Format](skill-format.md) | SKILL.md reference with annotations |
| [Directory Structure](directory-structure.md) | File layout and organization |
| [Script Execution](script-execution.md) | Script runtime and environment |
| [Validation Rules](validation-rules.md) | Field constraints and validation |
| [OpenSkills Extensions](openskills-extensions.md) | Features beyond the spec |
| [API Comparison](api-comparison.md) | Claude API vs OpenSkills mapping |

## Quick Start

### Creating a Skill

```bash
mkdir my-skill
cat > my-skill/SKILL.md << 'EOF'
---
name: my-skill
description: What this skill does. Use when you need to...
---

# My Skill

Instructions for using this skill...
EOF
```

### Testing with Claude

Skills created for OpenSkills work directly with Claude:

```bash
# Copy to Claude's skills directory
cp -r my-skill ~/.claude/skills/

# Use in Claude Code
claude "use the my-skill to..."
```

### Testing with OpenSkills

```bash
# Start the runtime
openskills serve --skills-dir ./skills

# Execute a skill
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "my-skill", "arguments": {}}'
```

## Legend

- `[SPEC]` - Implements the Agent Skills specification exactly
- `[OPENSKILLS]` - OpenSkills extension beyond the spec
