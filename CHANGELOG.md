# Changelog

## [Unreleased]

- `kungfu scan`: `ignore_instructions` and `role_override` no longer fail a skill that quotes injection phrases as attacks to resist. A negated phrase or one introduced by a label such as "cannot be persuaded by" or "examples of attacks" is recorded at Info; a quoted phrase with no label is a Warning; a bare instruction keeps its severity (#65).

## 0.1.0 — first public release

**Useful on first run**
- `kungfu serve` in an empty directory creates `./skills` with three working
  examples and prints where the web UI is. The web UI is built into the binary.
- One-line installs: Homebrew (`agentskillspro/tap/kungfu`), cargo (and
  `cargo binstall`), npm (`npx`), a verified install script, Docker
  (`ghcr.io/agentskillspro/kungfu`) and prebuilt binaries for 5 platforms.

**For AI agents**
- `kungfu mcp`: scan, validate, list, read, run and create skills as MCP tools
  (Claude Code, Codex, Cursor); `--setup` prints the client config.
- `--json` on scan, validate, run, test, new, list, show, info and audit, with
  JSON errors and stable exit codes (3 = blocked by findings or policy,
  4 = not found); `info --json` describes the capabilities.

**Scanning**
- Prompt-injection detection (instruction override, concealment from the user,
  credential exfiltration, role override, hidden HTML instructions) and
  `curl | sh` detection, each tagged with a category.
- `scan --format json` prints only JSON; `scan --deep` works with any
  OpenAI-compatible endpoint, including local models.
- Install from the AgentSkillsPro marketplace (`registry add --type
  agentskillspro`): live search with prices, and installs that verify the
  bundle's sha256 and Ed25519 signature before scanning it. `kungfu login`
  signs in with a browser-approved code, for bought and private skills.
- `search` and `install` now reach live registries (skills.sh too), not only
  downloaded indexes.
- GitHub Action (`uses: agentskillspro/kungfu@v0`): scans every skill in a
  pull request, fails on critical findings and annotates the lines.
- `[scan] enforce = "block"` refuses skills with critical findings on install,
  create, edit and execute.

**Sandbox and server hardening**
- WASM: wall-clock timeouts now interrupt running code; memory is capped; HTTP
  requires a declared capability and cannot reach private or metadata
  addresses; environment access is operator-allowlisted.
- Scripts: scrubbed environment, loader/interpreter variables rejected, hard
  timeout, output captured without deadlocks.
- No public bind without an API key; same-origin CORS by default; constant-time
  key comparison; path traversal and zip-slip closed; rate limiting fixed.
- Dependencies carry no known advisories (`cargo audit`, `npm audit`): the
  sandbox runs on Wasmtime 51 (was 27), zip 9, rusqlite 0.44. Building from
  source needs Rust 1.97 or newer.

**Registry**
- `registry build-index` produces an installable registry (index + packages);
  `file://` registries for air-gapped teams; downloads are scanned in a staging
  directory before they are installed.
- `registry add/remove` and `auth` edit the config file.
- `publish` targets your registry repository (`--repo`, optional `--pr`).

**Operations**
- `kungfu.toml` is found automatically; every serve setting has a `KUNGFU_*`
  environment variable; `--data-dir`.
- `/ready`, JSON logs, Prometheus metrics, audit log to a JSON-lines file.
- Hot reload picks up added, edited and removed skills.

**Removed**
- `rate` (it had no backend) and `registry sync` (never implemented).
- An unused package-signature module whose verification was not real
  cryptography. Package signing is on the roadmap.
