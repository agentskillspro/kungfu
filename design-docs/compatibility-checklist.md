# Multi-Provider Compatibility Checklist

Use this checklist when certifying a new SDK wrapper or provider integration. Every item must pass end-to-end (preferably automated) before we advertise "drop-in Claude Skills support" for that stack.

## 1. Runtime & Service
- [x] REST endpoints match `docs/local-service.md` (`/v1/skills`, `/v1/skills/content`, `/v1/skills/execute`, `/v1/skills/execute-script`, `/v1/skills/validate`).
- [x] Conformance suite passes against reference skills (`skills/echo-test`, `skills/hello-python`).
- [ ] Progressive disclosure verified: wrapper can stream `SKILL.md`, linked resources, and scripts on demand.

### Conformance Test Results (2024-12-02)

**Rust WASM Runtime v0.1.0** - All 31 tests passed

| Endpoint | Status | Tests |
|----------|--------|-------|
| `GET /health` | ✅ Pass | 2/2 |
| `GET /v1/skills` | ✅ Pass | 4/4 |
| `POST /v1/skills/execute` | ✅ Pass | 7/7 |
| `POST /v1/skills/execute-script` | ✅ Pass | 6/6 |
| `GET /v1/skills/content` | ✅ Pass | 4/4 |
| `POST /v1/skills/validate` | ✅ Pass | 7/7 |
| **Comprehensive Report** | ✅ Pass | 1/1 |

Run conformance suite: `cargo test --test conformance_suite`

## 2. SDK Wrapper Behavior
- [ ] Tool injection works for both `chat.completions.create` and `responses.create` (or provider equivalent).
- [ ] Streaming mode emits the same sequence of deltas/events as the base SDK.
- [ ] Policy controls (`allowedSkills`, `blockedSkills`) enforced.
- [ ] Hooks (`onSkillCall`, `onSkillResult`) fire with accurate payloads.
- [ ] Errors surface cleanly (validation failure, timeout, missing skill).

## 3. Provider-Specific Requirements
- [ ] Authentication / credential flow documented (env vars, azure resource IDs, etc.).
- [ ] Known limitations captured (max tool size, rate limits, unsupported parameters) with mitigation guidance.
- [ ] Fallback instructions included (e.g., how models should respond when a skill is blocked).

## 4. Example Applications
- [ ] At least one runnable sample per provider proving:
  - [ ] Direct skill execution (no `action`)
  - [ ] File read (`action: "read"`)
  - [ ] Script execution (`action: "execute_script"`)
- [ ] Sample instructions include streaming transcript when supported.

## 5. Release Artifacts
- [ ] Wrapper published on the target registry (PyPI, npm, crates.io, etc.).
- [ ] README / docs updated with provider matrix entry (version, date, maintainer).
- [ ] CI gate runs the compatibility suite for this provider on every release.
