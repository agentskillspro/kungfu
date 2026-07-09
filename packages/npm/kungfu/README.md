# @claudeskillspro/kungfu

**Agent Skills, secured.** Self-hosted, security-scanning skills server & registry for enterprises. Scan Claude Agent Skills (`SKILL.md`) for prompt injection, data exfiltration, and footguns before they run — then test, publish, and serve them behind your firewall.

```bash
# Security-scan a skill (static + optional LLM deep scan)
npx @claudeskillspro/kungfu scan ./my-skill

# Local, offline, deterministic snapshot tests
npx @claudeskillspro/kungfu test ./my-skill --input '{"message":"hello"}'

# Run your own private, scan-gated skills server
npx @claudeskillspro/kungfu serve --skills-dir ./skills --port 8400
```

This package downloads the prebuilt `kungfu` binary for your platform (via per-platform
`optionalDependencies`) and runs it. Alternatively install from source: `cargo install kungfu`.

Docs: https://kungfu.claudeskillspro.com · Source: https://github.com/claudeskillspro/kungfu · MIT.
