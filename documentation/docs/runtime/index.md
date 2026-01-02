# Runtime Overview

The OpenSkills Runtime is a single-binary server that discovers, manages, and executes skills.

## Features

- **Full Claude Skills Compatibility** - Same SKILL.md format, same behavior
- **Dual Execution Modes** - Native scripts or WASM sandbox
- **REST API** - HTTP endpoints for skill discovery and execution
- **Automatic Dependency Detection** - Parses scripts to identify requirements
- **Hot Reload** - Skills update automatically during development
- **Security** - TLS, API key auth, rate limiting, audit logging

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                      OpenSkills Runtime                         │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐ │
│  │  Skill Catalog  │  │ Script Executor │  │  WASM Sandbox   │ │
│  │                 │  │                 │  │                 │ │
│  │  - Discovery    │  │  - Python       │  │  - Wasmtime     │ │
│  │  - Indexing     │  │  - Bash         │  │  - Fuel limits  │ │
│  │  - Validation   │  │  - Env vars     │  │  - Memory caps  │ │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘ │
│           │                   │                    │           │
│           └───────────────────┼────────────────────┘           │
│                               │                                 │
│  ┌────────────────────────────┴────────────────────────────────┐│
│  │                        REST API                             ││
│  │  GET  /v1/skills          - List skills                     ││
│  │  POST /v1/skills/execute  - Execute skill                   ││
│  │  GET  /v1/skills/content  - Get skill content               ││
│  │  GET  /health             - Health check                    ││
│  └─────────────────────────────────────────────────────────────┘│
│                                                                 │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐ │
│  │   TLS/HTTPS     │  │   API Key Auth  │  │  Rate Limiting  │ │
│  └─────────────────┘  └─────────────────┘  └─────────────────┘ │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## Quick Start

```bash
# Start the server
openskills serve --skills-dir ./skills --port 8400

# List skills
curl http://localhost:8400/v1/skills

# Execute a skill
curl -X POST http://localhost:8400/v1/skills/execute \
  -H "Content-Type: application/json" \
  -d '{"skill_name": "hello-world", "arguments": {"name": "User"}}'
```

## CLI Commands

| Command | Description |
|---------|-------------|
| `openskills serve` | Start the HTTP server |
| `openskills run <skill>` | Execute a skill directly |
| `openskills validate <path>` | Validate a skill |
| `openskills info <skill>` | Show skill details |
| `openskills doctor` | System health check |

## Configuration

The runtime is configured via:

1. Command-line flags (highest priority)
2. Environment variables
3. Configuration file (`openskills.toml`)

See [Configuration](configuration.md) for details.

## Skill Discovery

The runtime discovers skills from:

1. **Local directory** - `--skills-dir ./skills`
2. **User directory** - `~/.openskills/skills/`
3. **Registry cache** - Downloaded from registries

Skills are indexed on startup and watched for changes.

## Execution Flow

```
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│   Request   │────▶│   Validate  │────▶│   Execute   │
│             │     │   Input     │     │   Skill     │
└─────────────┘     └─────────────┘     └─────────────┘
                                              │
                    ┌─────────────┐            │
                    │   Validate  │◀───────────┘
                    │   Output    │
                    └─────────────┘
                          │
                    ┌─────────────┐
                    │   Response  │
                    └─────────────┘
```

1. **Request** - Receive skill execution request
2. **Validate Input** - Check against `input_schema` if defined
3. **Execute** - Run script or WASM module
4. **Validate Output** - Check against `output_schema` if defined
5. **Response** - Return result with metadata

## Learn More

- [Configuration](configuration.md) - All configuration options
- [Script Execution](script-execution.md) - Python and Bash skills
- [WASM Execution](wasm-execution.md) - WebAssembly sandbox
- [Security](security.md) - Security model and best practices
