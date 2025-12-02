# OpenSkills Overview

OpenSkills Runtime executes skills - reusable, filesystem-based capabilities that extend AI agents with domain-specific expertise. It provides full compatibility with the Claude Skills format while adding secure WASM sandboxing.

## Why Use Skills

Skills solve three fundamental problems in AI agent development:

1. **Specialization**: Encapsulate domain expertise (financial analysis, code review, data processing) in reusable packages
2. **Reduce Repetition**: Write once, use across multiple agents and applications
3. **Compose Capabilities**: Build complex workflows by combining simple, focused skills

## OpenSkills Architecture

OpenSkills extends the Claude Skills format with two execution modes:

```
┌─────────────────────────────────────────────────────────────┐
│                     OpenSkills Runtime                       │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│   ┌─────────────────┐         ┌─────────────────────────┐   │
│   │  Script Mode    │         │      WASM Mode          │   │
│   │  (Native)       │         │      (Sandboxed)        │   │
│   ├─────────────────┤         ├─────────────────────────┤   │
│   │ • Python        │         │ • Isolated execution    │   │
│   │ • Bash          │         │ • Capability-based      │   │
│   │ • Full host     │         │ • Memory limits         │   │
│   │   access        │         │ • CPU metering          │   │
│   │ • Claude Skills │         │ • No host dependencies  │   │
│   │   compatible    │         │                         │   │
│   └─────────────────┘         └─────────────────────────┘   │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

### Execution Mode Detection

The runtime automatically detects which mode to use:

| Directory Contents | Execution Mode | Use Case |
|-------------------|----------------|----------|
| `scripts/` directory | Script (Native) | Claude Skills compatibility, local development |
| `skill.wasm` file | WASM (Sandboxed) | Production, untrusted skills |
| Neither | Instructions-only | Documentation, prompts |

Scripts take priority: if both `scripts/` and `skill.wasm` exist, Script mode is used.

## Skill Loading Model

OpenSkills uses a progressive loading approach:

### Level 1: Metadata
Loaded at startup from YAML frontmatter. Minimal footprint (~100 tokens per skill).

```yaml
---
name: my-skill
description: What this skill does and when to use it
---
```

### Level 2: Instructions
The markdown body of SKILL.md, loaded when the skill is triggered.

```markdown
# My Skill

Detailed instructions for how the skill works...
```

### Level 3: Execution
Scripts or WASM modules executed on-demand with full I/O capabilities.

## Comparison with Claude Skills

| Feature | Claude Skills | OpenSkills |
|---------|--------------|------------|
| SKILL.md format | Yes | Yes (compatible) |
| Python/Bash scripts | Yes | Yes |
| Sandboxed execution | No | Yes (WASM) |
| Network access | Platform-dependent | Configurable |
| Host dependencies | Required | Optional (WASM) |
| Deployment | Claude ecosystem | Anywhere |
| REST API | `/v1/skills` | `/v1/skills` (compatible) |

## Use Cases

### Local Development
Use Script mode for rapid iteration with full host access:
```bash
openskills serve --skills-dir ./my-skills
```

### Production Deployment
Use WASM mode for secure, isolated execution:
```bash
openskills serve --skills-dir ./production-skills --rate-limit 100
```

### Hybrid Approach
Mix Script and WASM skills in the same directory - the runtime handles both:
```
skills/
├── trusted-script-skill/     # Script mode (local tools)
│   ├── SKILL.md
│   └── scripts/main.py
└── untrusted-user-skill/     # WASM mode (sandboxed)
    ├── SKILL.md
    └── skill.wasm
```

## Next Steps

- [Skill Format](skill-format.md) - SKILL.md structure and fields
- [Script Execution](script-execution.md) - Python and Bash scripts
- [WASM Execution](wasm-execution.md) - Sandboxed WebAssembly modules
- [API Reference](api-reference.md) - REST API endpoints
- [Security](security.md) - Security model and best practices
