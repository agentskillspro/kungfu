# OpenSkills Registry Specification

This document describes the requirements for creating a registry compatible with the OpenSkills runtime.

## Overview

OpenSkills supports two types of registries:

| Type | Description | Discovery | Best For |
|------|-------------|-----------|----------|
| **Standard** | Pre-built SQLite index hosted on any HTTP server | Downloads `index.db` | Official registries, CDNs |
| **GitHub Tap** | Auto-discovers skills from GitHub repository | Uses GitHub API | Personal/org skill collections |

## Standard Registry

A standard registry consists of a pre-built SQLite index database and skill packages hosted on an HTTP server.

### Required Structure

```
registry/
├── index.db              # SQLite skill index (required)
└── skills/               # Skill packages
    └── {skill-name}/
        ├── SKILL.md      # Skill manifest (required)
        ├── skill.wasm    # WASM module (for wasm skills)
        └── scripts/      # Script files (for script skills)
```

### URLs

The runtime expects these URL patterns:

| Resource | URL Pattern |
|----------|-------------|
| Index | `{base_url}/index.db` |
| Skill Directory | `{base_url}/skills/{skill-name}/` |
| SKILL.md | `{base_url}/skills/{skill-name}/SKILL.md` |

### index.db Schema

The SQLite database must follow schema version 2:

```sql
-- Metadata table
CREATE TABLE metadata (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT DEFAULT (datetime('now'))
);

-- Required metadata entries
INSERT INTO metadata (key, value) VALUES ('schema_version', '2');
INSERT INTO metadata (key, value) VALUES ('registry_name', 'your-registry-name');
INSERT INTO metadata (key, value) VALUES ('last_rebuild', datetime('now'));

-- Skills table
CREATE TABLE skills (
    name TEXT PRIMARY KEY,           -- Unique skill name
    version TEXT NOT NULL,           -- Semantic version (e.g., "1.0.0")
    description TEXT NOT NULL,       -- Short description
    author TEXT,                     -- Author name/handle
    license TEXT,                    -- License identifier
    checksum TEXT NOT NULL,          -- SHA256 of skill package
    download_url TEXT NOT NULL,      -- URL or relative path to skill
    downloads INTEGER DEFAULT 0,     -- Download count
    published_at TEXT,               -- ISO 8601 timestamp
    tags TEXT,                       -- Comma-separated tags
    dependencies TEXT,               -- Comma-separated skill dependencies

    -- Verification
    verified INTEGER DEFAULT 0,      -- 0 = unverified, 1 = verified
    verified_at TEXT,                -- Verification timestamp
    verified_by TEXT,                -- Verifier username

    -- Source tracking
    source_repo TEXT,                -- Source repository URL
    source_commit TEXT,              -- Git commit hash

    -- Additional metadata
    homepage TEXT,                   -- Project homepage
    repository TEXT,                 -- Source code repository

    -- Timestamps
    created_at TEXT DEFAULT (datetime('now')),
    updated_at TEXT DEFAULT (datetime('now'))
);

-- Full-text search (optional but recommended)
CREATE VIRTUAL TABLE skills_fts USING fts5(
    name, description, tags, author,
    content='skills', content_rowid='rowid'
);

-- Indexes for performance
CREATE INDEX idx_skills_verified ON skills(verified);
CREATE INDEX idx_skills_downloads ON skills(downloads DESC);
CREATE INDEX idx_skills_published ON skills(published_at DESC);
```

### Building index.db

Use the CLI to build the index from a skills directory:

```bash
openskills registry build-index --skills-dir ./skills --output ./index.db
```

Or create it manually with SQLite:

```bash
sqlite3 index.db < schema.sql

# Add skills
sqlite3 index.db "INSERT INTO skills (name, version, description, checksum, download_url)
    VALUES ('my-skill', '1.0.0', 'My skill description', 'sha256...', 'skills/my-skill/');"
```

### Hosting Options

1. **GitHub Pages / Raw**
   ```
   https://raw.githubusercontent.com/{owner}/{repo}/{branch}/
   ```

2. **Static File Server**
   ```
   https://registry.example.com/
   ```

3. **S3 / Cloud Storage**
   ```
   https://bucket.s3.amazonaws.com/registry/
   ```

### Configuration Example

Add to `~/.openskills/config.toml`:

```toml
[[registry]]
name = "my-registry"
url = "https://raw.githubusercontent.com/myorg/skills-registry/main"
priority = 50
auth = "none"  # or "github" for private repos
enabled = true
```

---

## GitHub Tap Registry

A GitHub tap automatically discovers skills from any GitHub repository containing SKILL.md files.

### Required Structure

```
repo/
├── skills/                    # Recommended: skills in subdirectory
│   ├── skill-one/
│   │   └── SKILL.md
│   └── skill-two/
│       ├── SKILL.md
│       └── skill.wasm
└── SKILL.md                   # Optional: root-level skill
```

### Discovery Rules

The runtime discovers skills by:

1. Using GitHub API to fetch the repository tree
2. Finding all `SKILL.md` files
3. Extracting skill name from parent directory
4. Parsing SKILL.md frontmatter for metadata

### SKILL.md Requirements

Each skill must have a valid SKILL.md with YAML frontmatter:

```markdown
---
name: my-skill
description: A brief description of the skill
version: 1.0.0
---

# My Skill

Detailed documentation here...
```

**Required frontmatter fields:**
- `name` - Unique skill identifier (lowercase, alphanumeric, hyphens)
- `description` - Brief description (max 1024 chars)

**Optional frontmatter fields:**
- `version` - Semantic version (defaults to "1.0.0")
- `author` - Author name
- `license` - License identifier
- `tags` - Array of tags
- `input_schema` - JSON Schema for input validation
- `output_schema` - JSON Schema for output
- `dependencies` - Array of skill dependencies

### Configuration Example

Add to `~/.openskills/config.toml`:

```toml
[[registry]]
name = "myorg/skills"
url = "https://github.com/myorg/skills"
registry_type = "github"
github_repo = "myorg/skills"
branch = "main"
priority = 50
auth = "github"  # Uses GITHUB_TOKEN
enabled = true
```

### CLI Shortcut

```bash
# Generate config snippet
openskills registry add --github myorg/skills

# With custom branch
openskills registry add --github myorg/skills@develop
```

---

## Skill Package Format

Both registry types serve skills in the same format.

### Directory Structure

```
skill-name/
├── SKILL.md           # Manifest (required)
├── skill.wasm         # WASM module (for wasm runtime)
├── scripts/           # Scripts (for script runtime)
│   └── main.py
└── metadata.json      # Generated metadata (optional)
```

### SKILL.md Format

```yaml
---
name: calculator
description: Performs arithmetic calculations
version: 1.2.0
author: OpenSkills Team
license: MIT
tags:
  - math
  - utility
input_schema:
  type: object
  properties:
    operation:
      type: string
      enum: [add, subtract, multiply, divide]
    a:
      type: number
    b:
      type: number
  required: [operation, a, b]
output_schema:
  type: object
  properties:
    result:
      type: number
runtime:
  type: wasm
  module: skill.wasm
  timeout_ms: 5000
  max_memory_mb: 64
---

# Calculator Skill

A simple calculator that performs basic arithmetic operations.

## Usage

Send a JSON object with `operation`, `a`, and `b` fields.

## Examples

```json
{"operation": "add", "a": 5, "b": 3}
```

Returns: `{"result": 8}`
```

### Checksum Calculation

For standard registries, the checksum is SHA256 of the SKILL.md file:

```python
import hashlib
with open("SKILL.md", "rb") as f:
    checksum = hashlib.sha256(f.read()).hexdigest()
```

---

## Authentication

### Public Registries

No authentication required:

```toml
[[registry]]
name = "public-registry"
url = "https://example.com/registry"
auth = "none"
```

### GitHub Private Repositories

Use GitHub token authentication:

```toml
[[registry]]
name = "private-org/skills"
url = "https://github.com/private-org/skills"
registry_type = "github"
github_repo = "private-org/skills"
auth = "github"
```

Set token via environment or config:

```bash
export GITHUB_TOKEN=ghp_xxxxxxxxxxxx
```

Or in config:

```toml
[auth]
github_token = "ghp_xxxxxxxxxxxx"
```

### API Key Authentication

For registries requiring API keys:

```toml
[[registry]]
name = "enterprise-registry"
url = "https://skills.corp.example.com"
auth = "api-key"
auth_key_name = "enterprise"

[auth.api_keys]
enterprise = "your-api-key-here"
```

---

## Registry Priority

When multiple registries have the same skill, priority determines which is used:

```toml
[[registry]]
name = "official"
priority = 100  # Highest priority

[[registry]]
name = "community"
priority = 50   # Lower priority

[[registry]]
name = "experimental"
priority = 10   # Lowest priority
```

Higher numbers = higher priority. Use `registry:skill-name` syntax to install from a specific registry:

```bash
openskills install community:my-skill
```

---

## Verification Status

Skills can be marked as verified or unverified:

| Status | Value | Meaning |
|--------|-------|---------|
| Unverified | `0` | Not reviewed, use with caution |
| Verified | `1` | Reviewed and approved by maintainers |

### Marking Skills as Verified

```bash
# In a registry working directory
openskills registry verify my-skill --skills-dir ./skills

# Mark as unverified
openskills registry verify my-skill --skills-dir ./skills --unverify
```

This creates/updates `metadata.json` in the skill directory:

```json
{
  "verified": true,
  "verified_at": "2024-01-15T10:30:00Z",
  "verified_by": "maintainer-username"
}
```

---

## Creating a Registry

### Quick Start: GitHub Tap

1. Create a GitHub repository
2. Add skill directories with SKILL.md files
3. Users add your repo as a tap:
   ```bash
   openskills registry add --github yourname/skills
   ```

### Full Registry Setup

1. **Create repository structure:**
   ```bash
   mkdir my-registry && cd my-registry
   mkdir -p skills config
   ```

2. **Add registry config:**
   ```toml
   # config/registry.toml
   [registry]
   name = "my-registry"
   display_name = "My Skills Registry"
   url = "https://raw.githubusercontent.com/you/my-registry/main"
   version = "1.0.0"
   ```

3. **Add skills:**
   ```bash
   mkdir skills/hello-world
   cat > skills/hello-world/SKILL.md << 'EOF'
   ---
   name: hello-world
   description: A simple greeting skill
   ---
   # Hello World
   Returns a greeting message.
   EOF
   ```

4. **Build index:**
   ```bash
   openskills registry build-index --skills-dir ./skills --output ./index.db
   ```

5. **Commit and push:**
   ```bash
   git add .
   git commit -m "Initial registry setup"
   git push
   ```

6. **Users can now add your registry:**
   ```bash
   openskills registry add --name my-registry \
     --url "https://raw.githubusercontent.com/you/my-registry/main"
   openskills update
   openskills search hello
   ```

---

## Troubleshooting

### Index Not Found

```
Error: Registry 'my-registry' has no index
```

**Solution:** Run `openskills update` to fetch the index.

### GitHub API Rate Limit

```
Error: GitHub API returned 403
```

**Solution:** Set `GITHUB_TOKEN` for authenticated requests (5000/hour vs 60/hour).

### Invalid SKILL.md

```
Warning: Invalid SKILL.md format for skill-name
```

**Solution:** Ensure SKILL.md has valid YAML frontmatter with `name` and `description`.

### Checksum Mismatch

```
Error: Checksum mismatch: expected xxx, got yyy
```

**Solution:** Rebuild index.db after modifying skills:
```bash
openskills registry build-index --skills-dir ./skills --output ./index.db
```

---

## Reference

### CLI Commands

```bash
# List registries
openskills registry list

# Show registry status
openskills registry status

# Add standard registry
openskills registry add --name NAME --url URL

# Add GitHub tap
openskills registry add --github owner/repo

# Update all registries
openskills update

# Update specific registry
openskills update --registry NAME

# Build index
openskills registry build-index --skills-dir ./skills --output ./index.db

# Search (with registry filter)
openskills search query --registry NAME

# Install with registry prefix
openskills install registry-name:skill-name
```

### Environment Variables

| Variable | Description |
|----------|-------------|
| `GITHUB_TOKEN` | GitHub personal access token for private repos |
| `OPENSKILLS_AUTH_{NAME}` | API key for registry named `{NAME}` |

### Config File Location

- Linux/macOS: `~/.openskills/config.toml`
- Windows: `%USERPROFILE%\.openskills\config.toml`
