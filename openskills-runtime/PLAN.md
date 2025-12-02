# OpenSkills Runtime - Claude Skills Alignment Plan

## Executive Summary

OpenSkills Runtime is a **sandboxed execution environment for Claude Skills** that runs outside the Claude ecosystem. Skills use the same SKILL.md format as Claude Skills, but execute in a secure WASM sandbox.

## Current State vs Target State

### Current Format (skill.json) - REMOVING
```
my-skill/
├── skill.json    # JSON manifest (DEPRECATED - REMOVING)
├── skill.wasm    # WASM module
└── SKILL.md      # Optional docs
```

### Target Format (SKILL.md with frontmatter) - Claude Skills Compatible
```
my-skill/
├── SKILL.md           # Required: YAML frontmatter + markdown instructions
├── skill.wasm         # Default WASM module (or specify in runtime.module)
├── scripts/           # Optional: additional WASM modules
│   ├── helper.wasm
│   └── processor.wasm
└── resources/         # Optional: data files, templates, etc.
```

## Key Differences: Claude Skills vs OpenSkills Runtime

| Aspect | Claude Skills | OpenSkills Runtime |
|--------|--------------|-------------------|
| Execution | Host (Python/shell via Claude Code) | Sandboxed WASM |
| Format | SKILL.md only | SKILL.md + skill.wasm |
| Invocation | Model-invoked | API-driven |
| Capabilities | `allowed-tools` (Claude tools) | `capabilities` (sandbox perms) |
| Runtime | Claude Code environment | wasmtime sandbox |

## Roadmap

### Now: WASM-based execution
- Parse SKILL.md with YAML frontmatter
- Execute skill.wasm in sandbox
- Map capabilities to sandbox permissions

### Future: Native script execution
- Run Python scripts via Pyodide/WASM
- Run shell scripts via wasm-shell
- Full Claude Skills compatibility (run existing skills as-is)

## Implementation Plan

### Phase 1: SKILL.md as Only Manifest

**Goal**: Replace skill.json with SKILL.md YAML frontmatter.

#### 1.1 Add YAML parsing
- Add `serde_yaml` dependency to Cargo.toml
- Create frontmatter parser in `src/skill.rs`

#### 1.2 Define frontmatter schema (Claude Skills compatible + OpenSkills extensions)
```yaml
---
# === Claude Skills Standard Fields ===
name: my-skill                    # Required: lowercase, hyphens, max 64 chars
description: What it does         # Required: max 1024 chars, includes trigger terms

# === OpenSkills Runtime Extensions ===
runtime:
  type: wasm                      # wasm (script support future)
  module: skill.wasm              # Main WASM module (default: skill.wasm)
  modules:                        # Optional: additional WASM modules
    - scripts/helper.wasm
    - scripts/processor.wasm
  timeout_ms: 30000               # Execution timeout
  max_memory_mb: 128              # Memory limit

capabilities:
  network: outbound               # none | outbound | full
  http: true                      # Enable HTTP host functions
  env_vars:                       # Allowed environment variables
    - API_KEY
    - DATABASE_URL

input_schema:                     # JSON Schema for input validation
  type: object
  properties:
    message:
      type: string
  required: [message]

output_schema:                    # Optional: JSON Schema for output
  type: object
  properties:
    result:
      type: string
---

# My Skill

Instructions and documentation for the skill...

## Usage
Describe how to use the skill.

## Examples
Provide example inputs and outputs.
```

#### 1.3 Remove skill.json support
- Remove skill.json loading code
- Update LoadedSkill::from_dir() to only parse SKILL.md
- Remove existing skill.json files

### Phase 2: Map Claude Skills Concepts

#### 2.1 `allowed-tools` → `capabilities`
Claude's `allowed-tools` lists Claude Code tools. Map to sandbox capabilities:

| Claude Tool | OpenSkills Capability |
|-------------|----------------------|
| Read, Grep, Glob | `filesystem: [paths]` |
| Bash | `script: true` (future) |
| WebFetch | `http: true`, `network: outbound` |

#### 2.2 Skill discovery
- Parse `description` for trigger terms
- Expose via `/v1/skills` API for external orchestrators
- Add search/filter endpoint

### Phase 3: Update Codebase

#### 3.1 Files to modify

| File | Changes |
|------|---------|
| `Cargo.toml` | Add `serde_yaml` dependency |
| `src/skill.rs` | Add YAML frontmatter parsing, new `SkillManifest` fields |
| `src/registry.rs` | Update `LoadedSkill::from_dir()` to prefer SKILL.md |
| `src/server.rs` | No changes needed |
| `README.md` | Update skill format documentation |

#### 3.2 New files
- `src/frontmatter.rs` - YAML frontmatter parser
- `docs/CLAUDE_SKILLS_COMPAT.md` - Compatibility documentation

### Phase 4: Update Test Skills

#### 4.1 Convert echo-test skill
```yaml
---
name: echo-test
description: Echoes back input message with length. Use for testing basic skill execution.
runtime:
  type: wasm
  module: skill.wasm
  timeout_ms: 5000
  max_memory_mb: 16
input_schema:
  type: object
  properties:
    message:
      type: string
      description: Message to echo
  required: [message]
---

# Echo Test Skill

A simple skill that echoes back the input message.

## Usage

Input: `{"message": "hello"}`
Output: `{"echo": "hello", "length": 5}`

## Implementation

This skill demonstrates basic WASM skill structure:
1. Parse JSON input
2. Process data
3. Return JSON output
```

### Phase 5: Documentation Updates

#### 5.1 README.md updates
- Change "Skill Format" section to show SKILL.md format
- Add "Claude Skills Compatibility" section
- Update examples

#### 5.2 New documentation
- `docs/SKILL_FORMAT.md` - Complete SKILL.md specification
- `docs/MIGRATION.md` - Migrating from skill.json to SKILL.md
- `docs/CLAUDE_COMPAT.md` - Claude Skills compatibility notes

### Phase 6: Future Considerations

#### 6.1 Script execution (Phase 2+)
- Support Python scripts compiled to WASM via Pyodide
- Support shell scripts via wasm-shell
- Map `allowed-tools: Bash` to script capabilities

#### 6.2 MCP integration
- Expose OpenSkills as MCP server
- Allow Claude to invoke sandboxed skills via MCP tools

## Migration Path

### Existing skills
- Remove skill.json, create SKILL.md with equivalent frontmatter
- `openskills migrate` CLI command (future)

### New skills
- `openskills init` generates SKILL.md template
- No skill.json support

## Timeline

| Phase | Description | Priority |
|-------|-------------|----------|
| 1 | SKILL.md parsing | High |
| 2 | Concept mapping | High |
| 3 | Codebase updates | High |
| 4 | Test skill updates | Medium |
| 5 | Documentation | Medium |
| 6 | Future features | Low |

## Success Criteria

1. Skills load from SKILL.md with YAML frontmatter only
2. skill.json no longer supported
3. Documentation clearly explains Claude Skills relationship
4. Integration tests pass with SKILL.md format
5. Existing Claude Skills (with WASM modules) work out of the box
