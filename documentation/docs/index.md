# OpenSkills

**Build, share, and run Claude-compatible skills across any LLM provider.**

OpenSkills is an open-source framework that brings the Claude Skills paradigm to any model with an OpenAI-compatible API. Write skills once, run them everywhere - from Claude to GPT to open-source models.

---

## Why OpenSkills?

<div class="grid cards" markdown>

- :material-puzzle: **Claude-Compatible First**

    Skills work natively with Claude API, Claude Code, and Claude.ai. No modifications needed.

- :material-cloud-sync: **Provider-Agnostic**

    Same skills work with OpenAI, Azure OpenAI, and any OpenAI-compatible runtime (vLLM, Ollama, etc.).

- :material-shield-check: **Secure by Default**

    Optional WASM sandboxing with capability-based permissions for untrusted skills.

- :material-share-variant: **Shareable**

    Publish skills to the registry. Install skills with a single command.

</div>

---

## Quick Start

### Install the Runtime

```bash
# Download the latest release
curl -sSL https://openskills.dev/install.sh | bash

# Or build from source
git clone https://github.com/openskills/openskills
cd openskills/openskills-runtime
cargo build --release
```

### Run a Skill

```bash
# Start the runtime
openskills serve --skills-dir ./skills

# Execute a skill
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "hello-world", "arguments": {"name": "Developer"}}'
```

### Install from Registry

```bash
# Search for skills
openskills search "pdf processing"

# Install a skill
openskills install pdf-processor

# Run the installed skill
openskills run pdf-processor --input '{"file": "document.pdf"}'
```

---

## How It Works

```
┌─────────────────────────────────────────────────────────────────┐
│                        Your Application                         │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                     OpenSkills Runtime                          │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐ │
│  │  Skill Catalog  │  │ Script Executor │  │  WASM Sandbox   │ │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘ │
└─────────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌───────────────┐     ┌───────────────┐     ┌───────────────┐
│  Local Skills │     │    Registry   │     │ Private Repo  │
│  ./skills/    │     │  openskills/  │     │  your-org/    │
└───────────────┘     └───────────────┘     └───────────────┘
```

1. **Skill Catalog** - Discovers and indexes skills from local directories and registries
2. **Script Executor** - Runs Python/Bash scripts natively (like Claude Code)
3. **WASM Sandbox** - Executes untrusted skills in isolated WebAssembly modules

---

## Skill Format

Skills use the same format as Claude Skills - a `SKILL.md` file with YAML frontmatter:

```yaml
---
name: my-skill
description: What this skill does. Use when you need to...
---

# My Skill

Detailed instructions for the LLM on how to use this skill...

## Usage Examples

Show the model how to use this skill effectively.
```

OpenSkills extends this format with optional runtime configuration for WASM execution:

```yaml
---
name: my-skill
description: What this skill does.

# OpenSkills extensions (optional)
runtime:
  type: wasm
  timeout_ms: 30000
  max_memory_mb: 128

capabilities:
  network: outbound
  http: true
---
```

---

## Next Steps

<div class="grid cards" markdown>

- [:material-rocket-launch: **Getting Started**](getting-started/index.md)

    Install OpenSkills and run your first skill in 5 minutes.

- [:material-book-open-variant: **Core Concepts**](concepts/index.md)

    Understand how skills work and the execution model.

- [:material-pencil: **Write Your First Skill**](getting-started/first-skill.md)

    Create a skill from scratch with our step-by-step guide.

- [:material-cloud-upload: **Publish to Registry**](registry/publishing.md)

    Share your skills with the community.

</div>

---

## Community

- [GitHub Repository](https://github.com/openskills/openskills) - Source code and issues
- [Skill Registry](https://github.com/openskills/openskills-registry) - Browse and publish skills
- [Discussions](https://github.com/openskills/openskills/discussions) - Ask questions and share ideas

---

## License

OpenSkills is open-source software licensed under the [MIT License](https://github.com/openskills/openskills/blob/main/LICENSE).
