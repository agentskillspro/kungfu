# Core Concepts

Understanding the fundamental concepts behind OpenSkills.

## What are Skills?

A **skill** is a reusable, task-specific capability that extends what an LLM can do. Skills bridge the gap between what a model *knows* and what it can *do*.

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│      LLM        │────▶│     Skill       │────▶│     Result      │
│   "Calculate    │     │   calculator    │     │   "The answer   │
│    2 + 2"       │     │                 │     │    is 4"        │
└─────────────────┘     └─────────────────┘     └─────────────────┘
```

### Skills vs. Tools

| Aspect | Traditional Tools | Skills |
|--------|------------------|--------|
| **Definition** | Function signature + code | Manifest + documentation + code |
| **Discovery** | Hardcoded in prompts | Dynamic catalog lookup |
| **Instructions** | Embedded in system prompt | Loaded on-demand from SKILL.md |
| **Portability** | Provider-specific | Works across providers |
| **Distribution** | Part of application code | Standalone packages |

## The OpenSkills Model

OpenSkills implements a three-level progressive disclosure model:

### Level 1: Discovery

The LLM sees a catalog of available skills with names and descriptions:

```json
{
  "available_skills": [
    {"name": "calculator", "description": "Evaluate math expressions"},
    {"name": "web-search", "description": "Search the internet"},
    {"name": "pdf-reader", "description": "Extract text from PDFs"}
  ]
}
```

This is injected into the system prompt or tool definitions.

### Level 2: Instructions

When the LLM selects a skill, the full `SKILL.md` content is loaded:

```markdown
# Calculator

Evaluates mathematical expressions safely.

## Usage
Provide an expression like: {"expression": "2 + 2 * 3"}

## Supported Operations
- Basic arithmetic: +, -, *, /
- Parentheses: (2 + 3) * 4
- Powers: 2 ** 8
...
```

This gives the model detailed context on how to use the skill.

### Level 3: Execution

The skill runs and returns results:

```json
{
  "status": "ok",
  "output": {"result": 8, "expression": "2 + 2 * 3"}
}
```

## Key Components

### SKILL.md

The manifest file that defines a skill:

```yaml
---
name: my-skill              # Unique identifier
description: What it does   # Shown in skill catalog
---

# Instructions for the LLM

Detailed usage documentation...
```

### Runtime

The OpenSkills runtime that:

- Discovers and indexes skills
- Executes scripts or WASM modules
- Enforces resource limits and permissions
- Provides REST API for integration

### Registry

A repository of published skills:

- **Public Registry**: Community skills at `openskills/openskills-registry`
- **Private Registries**: Your organization's internal skills

## Execution Model

```
┌──────────────────────────────────────────────────────────────┐
│                         Request                              │
│  {"skill_name": "calculator", "arguments": {"expr": "2+2"}}  │
└──────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────────┐
│                      Input Validation                        │
│              (JSON Schema from SKILL.md)                     │
└──────────────────────────────────────────────────────────────┘
                              │
                              ▼
              ┌───────────────┴───────────────┐
              │                               │
              ▼                               ▼
┌─────────────────────────┐     ┌─────────────────────────┐
│     Script Mode         │     │      WASM Mode          │
│  (Python/Bash on host)  │     │  (Sandboxed WebAssembly)│
└─────────────────────────┘     └─────────────────────────┘
              │                               │
              └───────────────┬───────────────┘
                              ▼
┌──────────────────────────────────────────────────────────────┐
│                     Output Validation                        │
│              (JSON Schema from SKILL.md)                     │
└──────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────────┐
│                         Response                             │
│  {"status": "ok", "output": {"result": 4}, "metadata": {...}}│
└──────────────────────────────────────────────────────────────┘
```

## Learn More

- [What are Skills?](skills.md) - Deep dive into skill anatomy
- [Skill Format](skill-format.md) - Complete SKILL.md specification
- [Execution Modes](execution-modes.md) - Script vs WASM execution
