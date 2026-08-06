# KungFu — Agent Skills, Secured

**kungfu is an open-source, self-hosted skills server that security-scans Claude Agent Skills (`SKILL.md`) before they run** — detecting prompt injection, data exfiltration, and dangerous footguns, then letting your team test, publish (scan-gated), serve, and install skills entirely behind your firewall. Single Rust binary, WASM sandbox runtime, no cloud dependency. Built for enterprises that need on-prem, air-gapped, supply-chain-safe skill management.

*Create. Scan. Test. Publish. Trust — self-hosted.*

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Website](https://img.shields.io/badge/site-kungfu.claudeskillspro.com-6E56CF.svg)](https://kungfu.claudeskillspro.com)
[![Docs](https://img.shields.io/badge/docs-Agent%20Skills%20Spec-green.svg)](docs/agent-skills-spec/README.md)

Keywords: Claude skills security, Agent Skills scanner, prompt injection detection, self-hosted skills registry, enterprise skills server, `SKILL.md`, air-gapped, on-prem, supply chain security.

---

## The confidence stack

kungfu is part of a family of open-source tools for shipping Agent Skills you can trust. Each answers one question:

| Question | Tool | |
|---|---|---|
| Does the skill fire? | **[pruf](https://pruf.claudeskillspro.com)** | validation & tracing for `SKILL.md` |
| Is it safe? Can I self-host? | **[kungfu](https://kungfu.claudeskillspro.com)** | security scanning + private skills server |
| Which model should run it? | **[serum](https://serum.claudeskillspro.com)** | behavioral LLM testing & AQ scoring |
| Does it produce good output? | **[ClaudeSkillPro](https://www.claudeskillspro.com/benchmarks)** | curated skill evals & benchmarks |

kungfu's slot: **Safe + self-host.**

---

## Why KungFu?

The Agent Skills ecosystem has a critical security gap. Skills can contain:
- Prompt injection payloads hidden in SKILL.md
- Malicious URLs that exfiltrate data
- Scripts that download/execute external code
- Supply chain attacks via dependencies

**KungFu fills this gap with security-first skill management.**

```
CREATE  ──►  SCAN  ──►  TEST  ──►  PUBLISH  ──►  DISCOVER  ──►  RATE
   │          │                                                  │
   │      SECURITY                                               │
   └───────────────── ITERATE BASED ON FEEDBACK ◄──────────────┘
```

---

## Quick Start

Run without installing via npm:

```bash
# Security-scan a skill (static analysis; add --deep for LLM analysis)
npx @claudeskillspro/kungfu scan ./my-skill

# Local, offline, deterministic snapshot tests
npx @claudeskillspro/kungfu test ./my-skill --input '{"message": "hello"}'

# Run your own private, scan-gated skills server
npx @claudeskillspro/kungfu serve --skills-dir ./skills --port 8400
```

Or install the single binary from source:

```bash
cargo install kungfu-skills   # the binary is still `kungfu`
```

Then the full workflow:

```bash
# Create a new skill
kungfu new my-skill

# Scan for security issues
kungfu scan my-skill
kungfu scan my-skill --deep  # LLM-powered analysis

# Validate against spec
kungfu validate my-skill

# Test locally
kungfu test my-skill --input '{"message": "hello"}'

# Publish to registry (validates + scans first)
kungfu publish my-skill --repo owner/repo

# Install from registry
kungfu install pdf-processor --scan
```

---

## Security Scanning

KungFu provides multi-layer security scanning to detect vulnerabilities before they reach production.

### Static Analysis

```bash
kungfu scan my-skill
```

Detects:
- **URLs**: All external URLs in SKILL.md and scripts
- **Dangerous Patterns**: `eval()`, `exec()`, `subprocess`, `os.system()`
- **Hidden Characters**: Unicode tricks, zero-width chars
- **Obfuscated Code**: Base64, hex encoding
- **External Fetches**: `curl`, `wget`, `requests.get()`, `fetch()`

### LLM-Powered Deep Scan

```bash
kungfu scan my-skill --deep
```

Uses AI to analyze:
- **Semantic Match**: Does the code do what the description says?
- **Prompt Injection**: Hidden instructions in markdown
- **Behavior Analysis**: Could this skill exfiltrate data?

### Example Output

```
$ kungfu scan pdf-processor

Scanning skill for security issues...

Scan Results: pdf-processor
   Status: WARNING

   Issues:
   - [WARNING] Dangerous pattern at scripts/main.py:45
     subprocess.run with variable input
     Recommendation: Validate and sanitize input before passing to subprocess

   URLs Found:
   - https://api.pdf.co/v1/... (known API)

   Summary: 1 issues found: 0 critical, 1 warnings, 0 info
```

### Scan on Install

```bash
kungfu install pdf-processor --scan        # Warn on issues
kungfu install pdf-processor --scan-strict # Fail on critical issues
```

---

## Authoring Tools

### Create a New Skill

```bash
kungfu new my-skill
kungfu new my-skill --template skill  # Agent Skills format
```

Creates a properly structured skill directory:
```
my-skill/
├── SKILL.md           # YAML frontmatter + documentation
└── scripts/
    └── main.py        # Execution script
```

### Validate Against Spec

```bash
kungfu validate my-skill
```

Checks:
- SKILL.md format and required fields
- YAML frontmatter syntax
- Field constraints (lengths, formats)
- Directory structure

### Test Locally

```bash
kungfu test my-skill --input '{"message": "hello"}'
kungfu test my-skill --interactive   # Interactive mode
kungfu test my-skill --show-skill    # Show what agent sees
```

### Publish to Registry

```bash
# Push to your own repo
kungfu publish my-skill --repo owner/repo

# Submit PR to public registry
kungfu publish my-skill --pr

# Dry run (show what would happen)
kungfu publish my-skill --dry-run
```

Publishing automatically:
1. Validates the skill
2. Runs security scan
3. Pushes to GitHub

---

## Quality Signals

### Rate a Skill

```bash
kungfu rate pdf-processor --stars 4 -m "Works great for invoices"
```

### View Skill Details

```bash
kungfu show pdf-processor
kungfu show pdf-processor --full  # Include SKILL.md content
```

---

## Enterprise Features

Because kungfu is self-hosted and single-binary, it fits the environments enterprises actually run in:

- **Air-gapped / on-prem**: scan, test, and serve skills with no outbound calls — the static scanner and `kungfu test` are fully offline and deterministic.
- **Procurement & vendor review**: gate third-party skills through a security scan before they enter your registry; block on critical findings with `--scan-strict`.
- **Audit & compliance**: every install, scan, and publish is recorded in a queryable audit log (JSON-exportable).
- **SSO & access control via self-host**: run the server behind your own API key, TLS, and identity/proxy layer instead of a shared cloud registry.
- **Supply-chain safety**: private registries mean skills never leave your firewall, and scan-gated publishing keeps unvetted skills out.

### Audit Logging

Track all security-relevant operations:

```bash
kungfu audit                    # View recent entries
kungfu audit --limit 50         # More entries
kungfu audit --skill my-skill   # Filter by skill
kungfu audit --json             # Export as JSON
```

Logged events:
- Installs and uninstalls
- Security scans (with results)
- Publish operations
- Authentication changes

### Private Registries

```bash
# Add a private registry (any GitHub repo)
kungfu registry add company https://github.com/acme/skills

# Install with GitHub auth
GITHUB_TOKEN=xxx kungfu install secret-tool --registry company

# Configure auth
kungfu auth github --token ghp_xxx
```

---

## Runtime Features

KungFu also includes a full skill execution runtime with two modes:

| Mode | Use Case | Security |
|------|----------|----------|
| **Script** | Local dev, trusted skills | Scripts run directly |
| **WASM** | Production, untrusted skills | Fully sandboxed |

### Start the Server

```bash
kungfu serve --skills-dir ./skills --port 8400

# With security features
kungfu serve --tls-cert cert.pem --tls-key key.pem --api-key secret
```

### Interactive TUI

```bash
kungfu tui --mock           # Demo mode (no API key needed)
kungfu tui --skills-dir ./skills  # With real LLM
```

---

## Package Manager

### Install Skills

```bash
kungfu update                          # Sync registry index
kungfu search calculator               # Find skills
kungfu install calculator              # Install
kungfu install calculator --scan       # Install with security scan
kungfu list                            # List installed
kungfu uninstall calculator            # Remove
```

### GitHub Tap (Homebrew-style)

```bash
kungfu registry add --github myorg/skills
kungfu install myorg/skills:my-skill
```

---

## Skill Format

Skills are directories containing a `SKILL.md` file with YAML frontmatter:

```yaml
---
name: my-skill
description: What this skill does. Use when you need to...
author: Your Name
version: 1.0.0
tags:
  - utility
---

# My Skill

Instructions for the agent...
```

See [Skill Format Reference](docs/skill-format.md) for full specification.

---

## API Reference

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/v1/skills` | GET | List available skills |
| `/v1/skills/execute` | POST | Execute a skill |
| `/v1/skills/content` | GET | Get skill content |
| `/health` | GET | Health check |

See [API Reference](docs/api-reference.md) for details.

---

## CLI Reference

### Core Commands

| Command | Description |
|---------|-------------|
| `kungfu new <name>` | Create a new skill |
| `kungfu scan <path>` | Security scan |
| `kungfu validate <path>` | Validate against spec |
| `kungfu test <path>` | Test locally |
| `kungfu publish <path>` | Publish to registry |

### Package Management

| Command | Description |
|---------|-------------|
| `kungfu install <skill>` | Install a skill |
| `kungfu uninstall <skill>` | Remove a skill |
| `kungfu update` | Sync registry index |
| `kungfu search <query>` | Search for skills |
| `kungfu list` | List installed skills |

### Quality & Enterprise

| Command | Description |
|---------|-------------|
| `kungfu rate <skill>` | Rate a skill (1-5 stars) |
| `kungfu show <skill>` | View skill details |
| `kungfu audit` | View audit log |

### Runtime

| Command | Description |
|---------|-------------|
| `kungfu serve` | Start the server |
| `kungfu run <skill>` | Execute a skill directly |
| `kungfu tui` | Launch interactive TUI |
| `kungfu doctor` | Check system health |

---

## Documentation

### Agent Skills Spec Compliance

- [Spec Compliance Overview](docs/agent-skills-spec/README.md) - 100% compatibility
- [Skill Format Reference](docs/agent-skills-spec/skill-format.md) - SKILL.md with spec annotations
- [Directory Structure](docs/agent-skills-spec/directory-structure.md) - File layout
- [Script Execution](docs/agent-skills-spec/script-execution.md) - SKILL_INPUT and runtime
- [Validation Rules](docs/agent-skills-spec/validation-rules.md) - Field constraints
- [KungFu Extensions](docs/agent-skills-spec/kungfu-extensions.md) - Features beyond spec
- [API Comparison](docs/agent-skills-spec/api-comparison.md) - Claude API vs KungFu

### General Documentation

- [Overview](docs/overview.md) - Architecture and concepts
- [Skill Format](docs/skill-format.md) - SKILL.md structure and fields
- [Script Execution](docs/script-execution.md) - Python and Bash skills
- [WASM Execution](docs/wasm-execution.md) - Sandboxed WebAssembly skills
- [API Reference](docs/api-reference.md) - REST API endpoints
- [Security](docs/security.md) - Security model and best practices
- [Registry Specification](docs/registry.md) - Creating and hosting registries

---

## Building from Source

```bash
cargo build --release
```

---

## Links

- **Micro-site**: [kungfu.claudeskillspro.com](https://kungfu.claudeskillspro.com)
- **Documentation**: [docs/](docs/) · [Agent Skills Spec compliance](docs/agent-skills-spec/README.md)
- **ClaudeSkillPro marketplace & benchmarks**: [www.claudeskillspro.com/benchmarks](https://www.claudeskillspro.com/benchmarks)
- **Sibling tools**: [pruf](https://pruf.claudeskillspro.com) (skill validation & tracing) · [serum](https://serum.claudeskillspro.com) (behavioral LLM testing)
- **Source**: [github.com/claudeskillspro/kungfu](https://github.com/claudeskillspro/kungfu)

---

## License

MIT — see [LICENSE](LICENSE).
