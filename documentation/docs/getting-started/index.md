# Getting Started

Welcome to OpenSkills! This guide will help you get up and running quickly.

## What is OpenSkills?

OpenSkills is a runtime and SDK for executing **Claude Skills** - reusable task-specific capabilities that extend what LLMs can do. Skills are declarative packages that bundle:

- **Instructions** - How the LLM should use the skill
- **Execution logic** - Python scripts or WASM modules that do the actual work
- **Capability requirements** - What permissions the skill needs

## Why Use OpenSkills?

| Feature | Benefit |
|---------|---------|
| **Claude-Compatible** | Skills work identically in Claude Code, Claude API, and Claude.ai |
| **Provider-Agnostic** | Same skills work with OpenAI, Azure, and open-source models |
| **Two Execution Modes** | Native scripts for development, WASM sandbox for production |
| **Registry System** | Discover, install, and share skills easily |
| **Security-First** | Capability-based permissions and resource limits |

## Prerequisites

- **Operating System**: Linux, macOS, or Windows
- **For Script Skills**: Python 3.8+ or Bash
- **For Building**: Rust toolchain (for building from source)

## Quick Links

- [Installation](installation.md) - Install the OpenSkills runtime
- [Quick Start](quickstart.md) - Run your first skill in 5 minutes
- [Your First Skill](first-skill.md) - Write a skill from scratch

## Architecture Overview

```
┌─────────────────────────────────────────────────────────┐
│                   OpenSkills Runtime                    │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────┐ │
│  │   Catalog   │  │   Script    │  │      WASM       │ │
│  │   Manager   │  │   Runner    │  │     Sandbox     │ │
│  └─────────────┘  └─────────────┘  └─────────────────┘ │
│         │                │                  │          │
│         └────────────────┼──────────────────┘          │
│                          │                             │
│  ┌───────────────────────┴───────────────────────────┐ │
│  │                   REST API                        │ │
│  │    /v1/skills  /v1/skills/execute  /health       │ │
│  └───────────────────────────────────────────────────┘ │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

The runtime provides:

1. **Skill Discovery** - Finds and indexes skills from local directories and registries
2. **Script Execution** - Runs Python/Bash scripts directly on the host
3. **WASM Sandboxing** - Executes untrusted skills in isolated WebAssembly
4. **REST API** - HTTP endpoints for skill listing and execution

## Next Steps

Start with the [Installation Guide](installation.md) to get the OpenSkills runtime on your system.
