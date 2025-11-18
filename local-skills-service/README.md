# Local Skills Service

A lightweight Python runtime that emulates Claude's filesystem-based Skills environment locally. It exposes the `/v1/skills` APIs defined in `docs/local-service.md` so OpenAI-compatible SDKs can load skills, stream instructions, and run bundled scripts without relying on Anthropic's hosted sandbox.

## Features

- Hot-loads skills from a directory (default `../skills/`).
- Parses `SKILL.md` frontmatter for metadata and surfaces it via `/v1/skills`.
- Streams instruction/reference files with `/v1/skills/content` to mimic `bash: cat ...`.
- Executes declared commands from `skill.json` via `/v1/skills/execute` (arguments passed over stdin as JSON).
- Runs arbitrary scripts inside a skill directory with `/v1/skills/execute-script` for advanced workflows.
- Basic validation endpoint to lint skill structure before publishing.

## Project layout

```
local-skills-service/
├── pyproject.toml               # CLI entry point (openskills-service)
├── skills_service/              # Runtime code
│   ├── cli.py                   # Argument parsing + server bootstrap
│   ├── executor.py              # Subprocess helper
│   ├── registry.py              # Skill discovery + execution helpers
│   ├── server.py                # HTTP server + handlers
│   ├── skill.py                 # Dataclass for loaded skills
│   └── utils.py                 # Frontmatter + path helpers
└── README.md
```

A demo skill lives at `../skills/demo-echo` for quick smoke tests.

## Run locally

```bash
cd local-skills-service
python -m skills_service.cli --skills-dir ../skills --port 8400
# or, after installing with pip, run: openskills-service --skills-dir ../skills
```

Environment variables and CLI flags are kept minimal by design—pass a different `--skills-dir` to point at your own catalog.

## Example requests

1. **List skills**

```bash
curl http://127.0.0.1:8400/v1/skills | jq
```

2. **Read SKILL.md content**

```bash
curl "http://127.0.0.1:8400/v1/skills/content?skill=demo-echo&path=SKILL.md"
```

3. **Execute declared command**

```bash
curl -X POST http://127.0.0.1:8400/v1/skills/execute \
  -H 'Content-Type: application/json' \
  -d '{"skill_name":"demo-echo","arguments":{"message":"hello"}}'
```

4. **Run arbitrary script inside the skill**

```bash
curl -X POST http://127.0.0.1:8400/v1/skills/execute-script \
  -H 'Content-Type: application/json' \
  -d '{"skill_name":"demo-echo","script":"scripts/echo.py","argv":[],"stdin":"{\\"hello\\":true}"}'
```

## Skill manifest expectations

Each skill directory should contain:

- `SKILL.md` with YAML frontmatter (`name`, `description`).
- Optional `skill.json` describing default execution command:

```json
{
  "version": 1,
  "execution": {
    "type": "process",
    "command": ["python3", "scripts/task.py"],
    "timeout_ms": 30000,
    "env": {"REQUEST_TIMEOUT": "30"}
  }
}
```

`/v1/skills/execute` uses this block. If you omit it, you can still call `/v1/skills/execute-script` with explicit script paths.

## Limitations

- No sandboxing: scripts run directly on your machine. Use with trusted skills only.
- No watcher yet: call `GET /v1/skills/reload` (or restart) after changing skill files.
- Authentication, multi-tenant policy, and remote registries are out of scope for this first pass.

The intent is to provide a practical local target today; integrating with a hardened sandbox or remote orchestrator can happen later.
