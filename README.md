# OpenSkills SDK Wrapper

OpenSkills is an experimental SDK layer that brings the Claude Skills paradigm to any provider that exposes an OpenAI-compatible API surface. The goal is to make "skills" a first-class primitive across open-source, self-hosted, and hosted models by defining a consistent contract, orchestration guide, and local Skills Service that enriches requests before they reach the model. We mirror Claude's filesystem-based Skills architecture—metadata in YAML frontmatter, instruction bodies in `SKILL.md`, and optional resources/scripts that load on demand—so models running through the OpenAI SDK can benefit from the same progressive disclosure mechanics Anthropic documents in their Agent Skills guides.

## Background
Claude Skills introduce a declarative way to extend a conversational model with task-specific tools. A skill bundles:

- **Context contract** – What structured arguments a skill expects.
- **Execution target** – How and where the skill runs (HTTP service, function, workflow controller, etc.).
- **Result schema** – Normalized output that the model can inspect and pass back to the user.

This repository explores how to replicate those semantics for OpenAI SDKs (official `openai` package, community SDKs, and OpenAI-compatible gateways such as vLLM, llamafile, Ollama, etc.).

## Repository layout

```
README.md                – quickstart and concept summary
/local-skills-service    – runnable local runtime + CLI ✅
/docs                    – detailed guides and design notes ✅
/python-openskills       – Python wrapper around the OpenAI SDK ✅
/anthropic-openskills    – Python wrapper for Anthropic SDK 🚧
/skills                  – sample skills for smoke testing ✅
/npm-openskills          – Node/TypeScript wrapper ⏳
```

## Design goals

1. **Claude-compatible first** – All skills must work perfectly in Claude API, Claude Code, and Claude.ai without modification. WASM enhancements are optional for the OpenSkills runtime.
2. **Provider-agnostic** – Skills work for OpenAI, Azure OpenAI, and any OSS OpenAI-compatible runtime through the local service adapter.
3. **Deterministic contracts** – Skill discovery, invocation, and validation behave the same no matter which SDK issues the request.
4. **Progressive disclosure** – YAML frontmatter (name + description) loads as metadata; `SKILL.md` bodies and auxiliary files load only when the model triggers a skill; scripts run from disk with outputs fed back to the model.
5. **Composable orchestration** – Skills can fan-out to subprocesses, HTTP services, or other skills without changing the core wrapper.
6. **Local-first** – Developers can host the Skills Service locally to debug tooling flows before deploying.
7. **Safety aware** – Built-in policy hooks allow filtering which skills a model can auto-trigger and tracing every invocation.

## How it works

1. **Skill catalog** – Describe skills as filesystem packages with `SKILL.md` frontmatter (name + description) plus markdown, scripts, and resources. We provide tooling to translate those into JSON/YAML manifests that match Claude's schema and can be consumed by the wrapper and service.
2. **OpenAI SDK wrapper** – Intercepts `client.responses.create` / `chat.completions.create` calls and injects available skills via `functions` / `tool_calls` metadata, translating the skill metadata (level 1) into OpenAI tool definitions. When the model selects a skill, the wrapper streams the correct files/scripts (levels 2 and 3) via the Local Skills Service rather than stuffing everything into the prompt. Tool calls can declare `action: "read"` to stream `SKILL.md`, `action: "execute_script"` to run arbitrary helpers, or omit `action` to invoke the manifest command.
3. **Local Skills Service** – REST/gRPC daemon that presents a Claude-like VM interface. It exposes the skill metadata catalog, reads instruction files on demand, runs bundled scripts, and surfaces outputs/logs to the wrapper.
4. **Result reconciliation** – The wrapper returns the skill output back to the model response, preserving provenance fields and aligning with the plan/validate/execute patterns recommended in Anthropic's best-practice guides.

## Quickstart

1. Define your skills as filesystem bundles (see `skills/demo-echo` for a starter).
2. Run the Local Skills Service: `python -m skills_service.cli --skills-dir ./skills` (see `local-skills-service/README.md`).
3. Wrap your OpenAI client with the provided helper (see `docs/openai-wrapper.md`).
4. Call `client.responses.create` or `client.chat.completions.create` as usual. The wrapper handles discovery, invocation, schema validation, and retries.

## Documentation

- `docs/skills-concepts.md` – Claude skill constructs mapped to OpenAI terminology.
- `docs/openai-wrapper.md` – Wrapper API, lifecycle hooks, and integration examples.
- `docs/anthropic-wrapper.md` – Anthropic SDK integration architecture and API design.
- `docs/anthropic-wrapper-roadmap.md` – Implementation plan for Anthropic SDK wrapper.
- `docs/local-service.md` – Local Skills Service contract, endpoints, deployment notes.
- `docs/roadmap.md` – Milestones and open questions.
- `docs/skill-authoring.md` – Summary of Claude's authoring best practices and how to keep OpenSkills packages compatible.
- `docs/wasm-runtime-architecture.md` – Complete WASM sandbox runtime design with Rust binary, local/remote modes, and mobile support.
- `docs/skills-as-knowledge-assets.md` – Business models for monetizing process and workflow knowledge via skills marketplace.
- `docs/compatibility-checklist.md` – Requirements every provider wrapper must meet before we claim “drop-in” support.

## Packages

- `local-skills-service/` – Python CLI that exposes the filesystem-based runtime locally.
- `python-openskills/` – Python wrapper around the OpenAI SDK (install: `pip install openskills`).
- *(in progress)* `anthropic-openskills/` – Python wrapper for the official Anthropic SDK (install: `pip install anthropic-openskills`).
- *(planned)* `npm-openskills/` – Node/TypeScript wrapper (install: `npm install @openskills/client`).

## Status

- ✅ **Phase 1 Complete**: Local runtime + CLI (`local-skills-service`) that serves skill metadata, streams files, and executes scripts.
- ✅ **Phase 1 Complete**: Python wrapper (`python-openskills`) that injects skills into OpenAI chat completions and routes tool calls through the runtime.
- 🚧 **Phase A (In Progress)**: Anthropic SDK wrapper (`anthropic-openskills`) that extends the official Anthropic SDK to support OpenSkills. See [`docs/anthropic-wrapper.md`](./docs/anthropic-wrapper.md) for architecture and [`docs/anthropic-wrapper-roadmap.md`](./docs/anthropic-wrapper-roadmap.md) for implementation plan.
- 🚧 **Phase 3 (Next)**: WASM Sandbox Runtime (Rust Binary) with secure skill execution, local and remote modes, and full Claude Skills compatibility. See [`docs/wasm-runtime-architecture.md`](./docs/wasm-runtime-architecture.md) for the complete design.
- 🚧 **Coming up**: Node/TypeScript wrapper, Responses API / streaming coverage, and richer policy controls (see [`docs/roadmap.md`](./docs/roadmap.md)).

Contributions are welcome—grab any open milestone in the roadmap or propose new ones that help us reach provider-agnostic Claude-style skills.
