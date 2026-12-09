# @agentskillspro/kungfu

**Agent Skills, secured.** Self-hosted, security-scanning skills server & registry for enterprises. Scan Claude Agent Skills (`SKILL.md`) for prompt injection, data exfiltration, and footguns before they run — then test, publish, and serve them behind your firewall.

```bash
# Security-scan a skill (static + optional LLM deep scan)
npx @agentskillspro/kungfu scan ./my-skill

# Local, offline, deterministic snapshot tests
npx @agentskillspro/kungfu test ./my-skill --input '{"message":"hello"}'

# Run your own private, scan-gated skills server
npx @agentskillspro/kungfu serve --skills-dir ./skills --port 8400
```

This package downloads the prebuilt `kungfu` binary for your platform (via per-platform
`optionalDependencies`) and runs it. Alternatively: `cargo install kungfu-skills`.

Docs: https://kungfu.agentskillspro.com · Source: https://github.com/agentskillspro/kungfu · MIT.
