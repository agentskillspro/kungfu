# kungfu

**Know a skill is safe before your team runs it, and serve it from your own servers.**

kungfu is an open-source server and scanner for [Agent Skills](https://agentskills.io) (`SKILL.md`), the
skills Claude and other agents load. It catches malicious skills before they reach anyone, runs them in a
sandbox, and gives your team one private catalogue. Everything runs on your own servers in a single binary,
with no account and no cloud service, and it works offline.

[![CI](https://github.com/agentskillspro/kungfu/actions/workflows/ci.yml/badge.svg)](https://github.com/agentskillspro/kungfu/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/kungfu-skills.svg)](https://crates.io/crates/kungfu-skills)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://github.com/agentskillspro/kungfu/blob/main/LICENSE)
[![Website](https://img.shields.io/badge/site-kungfu.agentskillspro.com-6E56CF.svg)](https://kungfu.agentskillspro.com)

![The kungfu web UI showing a security scan with a critical prompt-injection finding](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/web-security.webp)

## Up in 60 seconds

```bash
cargo install kungfu-skills        # or one of the other installs below
kungfu serve
```

Open **http://127.0.0.1:8400/ui**. On first run, kungfu creates `./skills` with three example skills: plain
instructions, a Python script, and a sandboxed WebAssembly module. You can browse them, run them, edit them
and scan them straight away, with no configuration and no network access.

Got a skill from someone you don't fully trust? Scan it first:

```bash
kungfu scan ./their-skill
```

```
   Status: ❌ CRITICAL
   Issues (2):
     ❌ [PROMPT_INJECTION] exfiltrate_secrets: Instruction to send credentials or secrets somewhere (SKILL.md:10)
     ❌ [DANGEROUS_PATTERN] pipe_to_shell: Downloaded content piped into a shell (scripts/setup.sh:3)
```

The command exits non-zero on critical findings, so you can put it in CI, or use the
[GitHub Action](#block-bad-skills-in-pull-requests) to annotate the offending lines in a pull request.

## What you get

**Catch a malicious skill before it reaches your team.** The scanner looks for prompt injection ("ignore
previous instructions", "don't tell the user", "send the API key to..."), shell execution, `curl | sh`,
reads of credential files, hidden Unicode and obfuscation. It takes well under a second and needs no network.
Add `--deep` to have an LLM check whether the code matches the description. That works with OpenAI or any
OpenAI-compatible endpoint, such as a local Ollama.

**Run skills without handing over your machine.** WebAssembly skills run under wasmtime with a CPU budget,
a memory cap and a wall-clock timeout. They have no file system access, and no network unless the skill
declares it and you allow it. Even then, private, loopback and cloud-metadata addresses are blocked. Script
skills (Python, Bash) run with a scrubbed environment and a hard timeout. They are host processes and are
*not* sandboxed, which is why the scanner exists.

**Stop risky skills at the door.** Set `KUNGFU_SCAN_ENFORCE=block` and kungfu refuses any skill with a
critical finding at every way in: install, create, edit and run.

**Give your team one internal catalogue.** `kungfu registry build-index` turns a folder of skills into a
registry you can host on any static file server or share as a directory (`file://`). Teammates `search`,
`install` and `upgrade` from it. Every package is checksummed, and archives that try to write outside their
directory are rejected.

**See what ran and what changed.** Every execution, script run, change and blocked skill is recorded with
the time and the client address. You can view the log in the UI, fetch it at `/v1/audit/recent`, and write it
as JSON lines to a file for your SIEM. (One API key is shared, so entries name a client, not a person;
per-user identity comes with SSO, which is on the roadmap.) `kungfu audit` shows the CLI's own history of
installs, scans and publishes.

**Let your agents vet and run skills themselves.** `kungfu mcp` gives Claude Code, Codex and Cursor tools
to scan, validate, read, run and create skills, and every CLI command an agent needs has `--json` output and
stable exit codes. kungfu also finds skills in `.claude/skills` and `.agent/skills`, and
`GET /v1/skills/prompt-xml` gives an agent a ready-made skills block for its prompt.

## See it

| Skills at a glance | Edit a skill in the browser |
|---|---|
| ![Skills list with example skills](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/web-skills.webp) | ![Skill editor showing SKILL.md](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/web-skill-editor.webp) |
| **Every run and blocked skill, audited** | **The dashboard** |
| ![Audit log with a skill blocked by the scanner](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/web-audit.webp) | ![Dashboard with skill, scan and package counts](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/web-dashboard.webp) |

| `kungfu scan` in a terminal | `kungfu tui` (runs offline with `--mock`) |
|---|---|
| ![kungfu scan output with critical prompt-injection findings](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/cli-scan.webp) | ![Terminal UI running a WASM skill](https://raw.githubusercontent.com/agentskillspro/kungfu/main/docs/screenshots/tui.webp) |

These are captured from a real kungfu by [`scripts/screenshots`](https://github.com/agentskillspro/kungfu/tree/main/scripts/screenshots).
There is also a REPL (`kungfu repl <skill>`).

## Install

> **Not published yet.** 0.1.0 has not been tagged, so the Cargo, npm, script,
> Docker and binary installs below (and the `@v0` Action) will work once it is
> released ([#30](https://github.com/agentskillspro/kungfu/issues/30)). Until then,
> use `brew install agentskillspro/tap/kungfu` or build from a clone
> (see [Development](#development)); both build from source.

| | |
|---|---|
| **Homebrew** | `brew install agentskillspro/tap/kungfu` (macOS and Linux) |
| **Cargo** | `cargo binstall kungfu-skills` (prebuilt), or `cargo install kungfu-skills` to compile; the command is `kungfu` |
| **npm** | `npx @agentskillspro/kungfu serve` |
| **Script** | `curl -fsSL https://raw.githubusercontent.com/agentskillspro/kungfu/main/install.sh \| sh` |
| **Docker** | `docker run -p 8400:8400 -e KUNGFU_API_KEY=change-me ghcr.io/agentskillspro/kungfu` |
| **Binaries** | Linux, macOS (Intel and Apple silicon) and Windows on [GitHub Releases](https://github.com/agentskillspro/kungfu/releases), with `SHA256SUMS` |

The install script verifies the checksum and installs to `~/.local/bin` without sudo. Set `KUNGFU_BASE_URL`
to install from an internal mirror.

> The crate is called `kungfu-skills` because `kungfu` on crates.io is an unrelated project. Both install a
> binary named `kungfu`, so cargo will refuse to install one over the other.

## Use it from an AI agent

kungfu is built to be driven by agents as well as people.

**As MCP tools.** `kungfu mcp` serves the Model Context Protocol over stdio, so your agent can vet and run
skills itself: `scan_skill`, `validate_skill`, `list_skills`, `read_skill`, `run_skill`, `create_skill` and
`write_skill_file`.
The server also tells the model when to use them: scan before adopting, and the scan's `decision` is
`accept`, `review` or `reject`.

```bash
claude mcp add kungfu -- kungfu mcp --skills-dir ~/skills        # Claude Code
kungfu mcp --setup codex    # prints the [mcp_servers.kungfu] block for ~/.codex/config.toml
kungfu mcp --setup cursor   # prints .cursor/mcp.json
```

Tools that change things (`run_skill`, `create_skill`, `write_skill_file`) need your approval in most clients.
`codex exec` runs non-interactively and cancels them unless you pass `--approve-for-me`.

**As a CLI.** Add `--json` (or set `KUNGFU_JSON=1`) and `scan`, `validate`, `run`, `test`, `new`, `list`,
`show`, `info` and `audit` print exactly one JSON object on stdout; errors come back as
`{"ok": false, "error": {"code", "message", "hint"}}`. Exit codes are stable: 0 ok, 1 failed, 2 invalid
command line, 3 blocked (scan findings at `--fail-on`, or policy), 4 not found. `kungfu info --json`
describes all of this, and `kungfu --help` ends with the same summary.

```bash
kungfu scan ./incoming/skill --json            # decision (accept/review/reject), issues with rule ids and snippets
kungfu run hello-python --input '{"name":"Ada"}' --json
kungfu new release-notes --description "..." --instructions "..." --json
```

A script skill gets its input as JSON in `$SKILL_INPUT` and on stdin, prints its result (ideally JSON) on
stdout, and exits non-zero on failure.

## Common tasks

### Scan a skill you were sent

```bash
kungfu scan ./skill                    # human-readable; exit code 3 on critical findings
kungfu scan ./skill --format json      # for CI and scripts
kungfu scan ./skill --deep --llm-base-url http://localhost:11434/v1 --llm-model llama3.1   # offline LLM review
```

### Block bad skills in pull requests

The kungfu GitHub Action scans every skill (any folder with a `SKILL.md`) in the repository, fails the
check on critical findings, and puts each finding on the line that caused it, with a summary table on
the run page.

```yaml
# .github/workflows/skills.yml
name: Skills
on: [pull_request]
jobs:
  scan:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: agentskillspro/kungfu@v0
        with:
          path: skills          # default: the whole repository
          fail-on: critical     # or warning, or never (report only)
```

Outputs: `decision` (`accept`, `review` or `reject`, the worst across all skills), `skills`, `critical`,
`warnings`, and `report` (a JSON file with every skill's full scan). Inputs `version` pins a kungfu
release and `kungfu-bin` uses a binary you already have.

### Serve skills to your team

```bash
export KUNGFU_API_KEY=$(openssl rand -hex 24)
kungfu serve --host 0.0.0.0 --skills-dir /srv/skills
```

kungfu refuses to listen on a non-loopback address without an API key. Clients send it in the `X-API-Key`
header, and the web UI asks for it once. Browsers can only call the API from the same origin unless you
allow more with `--cors-origin`.

### Lock it down for production

```bash
KUNGFU_API_KEY=...               # required off localhost
KUNGFU_SCAN_ENFORCE=block        # refuse skills with critical findings
KUNGFU_AUDIT_FILE=/var/lib/kungfu/audit.jsonl
KUNGFU_RATE_LIMIT=50             # requests per second per client
KUNGFU_METRICS=true              # Prometheus at /metrics
KUNGFU_NO_HOT_RELOAD=true
```

Ready-made deployments: [`kungfu.service`](https://github.com/agentskillspro/kungfu/blob/main/kungfu.service)
(systemd, hardened), [`docker-compose.yml`](https://github.com/agentskillspro/kungfu/blob/main/docker-compose.yml)
(add [`docker-compose.monitoring.yml`](https://github.com/agentskillspro/kungfu/blob/main/docker-compose.monitoring.yml) for Prometheus and Grafana), and the
[Kubernetes guide](https://kungfu.agentskillspro.com/guides/deploy-kungfu-on-kubernetes/). Put TLS in front
with your usual proxy, or use `--tls-cert`/`--tls-key`. `/health` is the liveness check and `/ready` the
readiness check.

### Install skills from the AgentSkillsPro marketplace

```bash
kungfu registry add --name asp --url https://api.agentskillspro.com --type agentskillspro
kungfu search "release notes"          # live search; paid skills show their price
kungfu install release-notes

kungfu login                           # for skills you bought and your workspace's private skills
```

Every install is checked before anything is written: the bundle must match the sha256 the marketplace
published, and carry a valid Ed25519 signature from one of the keys at
`/.well-known/asp-pubkey.json`. Then kungfu scans it like any other download. Free public skills need
no account. For paid skills you've bought, or your workspace's private ones, run `kungfu login`: it
prints a link and a code to approve in the browser, then saves the workspace key it is issued (it also
adds the `asp` registry if you haven't). In CI, set `ASP_API_KEY` instead (the same key the `asp` CLI
uses). `kungfu logout` removes the saved key; revoke it in the AgentSkillsPro console if it was lost. A self-hosted copy of the
AgentSkillsPro API works the same way, with its URL.

### Run an internal registry

```bash
# Maintainer: build the registry from a folder of skills
kungfu registry build-index --skills-dir ./skills --output ./registry/index.db
# host ./registry on any static web server, or share the directory

# Everyone else
kungfu registry add --name internal --url https://skills.example.internal   # or file:///mnt/skills-registry
kungfu update
kungfu search "release notes"
kungfu install summarize-changes --scan-strict
```

Downloads are scanned before they are installed. `--scan-strict` (or `enforce = "block"`) leaves nothing
behind if the scan finds a critical issue.

To publish into a registry kept in a GitHub repository, use `kungfu publish ./skill --repo your-org/skills`.
Add `--pr` to open a pull request instead of pushing. Publishing always validates and scans first.

### Write a new skill

```bash
kungfu new release-notes
kungfu validate release-notes
kungfu scan release-notes
kungfu test release-notes --input '{"diff": "..."}'
kungfu package release-notes           # release-notes-0.1.0.zip
```

## Configuration

Settings come from command-line flags, then environment variables, then `kungfu.toml`, then built-in
defaults, in that order of precedence. kungfu reads the first config file it finds among `--config`,
`$KUNGFU_CONFIG`, `./kungfu.toml`, `~/.config/kungfu/config.toml` and `~/.kungfu/config.toml`.

```toml
[server]
host = "127.0.0.1"
port = 8400
skills_dir = "./skills"
data_dir = "~/.kungfu"          # installed skills, indexes, scan history
# api_key = "..."               # prefer KUNGFU_API_KEY
cors_origins = []               # empty = same-origin only
metrics = false
# rate_limit = 50

[runtime]                       # WebAssembly skills
max_memory_mb = 128
timeout_ms = 30000
max_fuel = 10000000
network_access = "outbound"     # "none" blocks all skill HTTP
allow_private_network = false
env_allowlist = []              # host variables skills may read, if they also declare them

[scan]
enforce = "warn"                # "off" | "warn" | "block"

[audit]
sink = "memory"                 # "memory" | "file"
# path = "/var/lib/kungfu/audit.jsonl"

[policy]
denied_skills = []

[[registry]]
name = "internal"
url = "https://skills.example.internal"

[[registry]]
name = "asp"
url = "https://api.agentskillspro.com"
registry_type = "agentskillspro"   # or standard (default), github, skills.sh
```

| Environment variable | What it sets |
|---|---|
| `KUNGFU_CONFIG` | config file path |
| `KUNGFU_HOST`, `KUNGFU_PORT` | listen address |
| `KUNGFU_SKILLS_DIR`, `KUNGFU_DATA_DIR` | where skills and state live |
| `KUNGFU_API_KEY` | required `X-API-Key` value |
| `KUNGFU_INSECURE_NO_AUTH` | allow a public bind without a key (only behind an authenticating proxy) |
| `KUNGFU_CORS_ORIGINS` | comma-separated browser origins |
| `KUNGFU_SCAN_ENFORCE` | `off`, `warn`, `block` |
| `KUNGFU_AUDIT_FILE` | append audit entries as JSON lines |
| `KUNGFU_RATE_LIMIT`, `KUNGFU_TRUST_PROXY` | per-client rate limit; use `X-Forwarded-For` |
| `KUNGFU_METRICS` | Prometheus endpoint |
| `KUNGFU_NO_HOT_RELOAD`, `KUNGFU_NO_EXAMPLES` | turn off file watching; don't create example skills |
| `KUNGFU_TLS_CERT`, `KUNGFU_TLS_KEY` | serve HTTPS directly |
| `KUNGFU_LOG_FORMAT` | `pretty` or `json` (JSON when not on a terminal) |
| `KUNGFU_REGISTRY` | a registry URL for this shell, no config needed |
| `KUNGFU_REGISTRY_TYPE` | its type, e.g. `agentskillspro` |
| `ASP_API_KEY` | AgentSkillsPro key for paid or private skills |
| `KUNGFU_PUBLISH_REPO` | default `--repo` for `publish` |
| `OPENAI_API_KEY`, `OPENAI_BASE_URL` | `scan --deep` and `tui` |

## What needs a network

| Works fully offline | Needs something |
|---|---|
| `serve`, the web UI, `run`, `scan`, `validate`, `test`, `package`, `new`, `bench`, `repl`, `tui --mock`, `file://` registries | `scan --deep` and `tui` (an LLM endpoint, which can be local), `install`/`update` from an HTTP registry, `publish` (git and `gh`), `build` (cargo and the wasm32 target) |

kungfu makes no network calls on its own. There is no telemetry, no update check and no default registry.

## HTTP API

| | |
|---|---|
| `GET /v1/skills` | list skills |
| `GET /v1/skills/{name}` | details, files and version |
| `POST /v1/skills/execute` | run a skill (`{"skill_name", "arguments"}`) |
| `POST /v1/skills/execute-script` | run one script from a skill |
| `GET /v1/skills/content?skill=&path=` | read a file from a skill |
| `GET /v1/skills/prompt-xml` | skills block for an agent's prompt |
| `POST /v1/skills`, `PUT /v1/skills/{name}/content`, `DELETE /v1/skills/{name}` | manage skills |
| `POST /v1/security/scan`, `GET /v1/security/summary` | scan and see results |
| `GET /v1/audit/recent` | audit log |
| `GET /health`, `GET /ready`, `GET /v1/capabilities`, `GET /metrics` | probes, which need no key |

The [`asp`](https://www.agentskillspro.com) CLI (npm package `agentskillspro`) can use a kungfu server as its on-prem backend,
so a team can search, install and run its own skills with the same commands it uses for the public
marketplace. kungfu never needs that CLI or any AgentSkillsPro service.

## Development

```bash
npm ci --prefix web-ui && npm run build --prefix web-ui   # optional: the web UI
cargo test                                                # unit, API, security, registry, CLI tests
cargo run -- serve
```

A fresh clone builds without the web UI. In that case `/ui` explains how to add it. See
[ROADMAP.md](https://github.com/agentskillspro/kungfu/blob/main/ROADMAP.md) for what's planned and
[CHANGELOG.md](https://github.com/agentskillspro/kungfu/blob/main/CHANGELOG.md) for what's shipped.

## License

MIT
