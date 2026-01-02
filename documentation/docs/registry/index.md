# Registry Overview

The OpenSkills Registry is a system for discovering, sharing, and distributing skills.

## What is a Registry?

A registry is a repository that hosts skill packages. It provides:

- **Skill Index** - SQLite database with skill metadata
- **Skill Packages** - Directories containing SKILL.md and optional WASM/scripts
- **Verification** - Trust indicators for reviewed skills

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                      OpenSkills Runtime                         │
│                                                                 │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │                    Registry Manager                      │   │
│  │  - Fetches index.db from configured registries          │   │
│  │  - Downloads skill packages on install                   │   │
│  │  - Caches skills locally                                 │   │
│  └─────────────────────────────────────────────────────────┘   │
│                              │                                  │
└──────────────────────────────┼──────────────────────────────────┘
                               │
         ┌─────────────────────┼─────────────────────┐
         │                     │                     │
         ▼                     ▼                     ▼
┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐
│ openskills-     │  │  my-org/        │  │  my-private/    │
│ registry        │  │  skills-repo    │  │  internal       │
│ (public)        │  │  (org)          │  │  (private)      │
└─────────────────┘  └─────────────────┘  └─────────────────┘
```

## Public Registry

The official public registry at [openskills/openskills-registry](https://github.com/openskills/openskills-registry):

| Resource | URL |
|----------|-----|
| Repository | `github.com/openskills/openskills-registry` |
| Index | `raw.githubusercontent.com/.../index.db` |
| Skills | `raw.githubusercontent.com/.../skills/{name}/` |

### Default Configuration

The public registry is configured by default:

```toml
[[registry]]
name = "openskills-public"
url = "https://raw.githubusercontent.com/openskills/openskills-registry/main"
priority = 100
```

## Verification Status

Skills have verification status:

| Status | Badge | Description |
|--------|-------|-------------|
| **Verified** | `[VERIFIED]` | Reviewed by maintainers |
| **Unverified** | `[UNVERIFIED]` | Not yet reviewed |

```bash
# Search only verified skills
openskills search "calculator" --verified

# Show verification status
openskills info calculator
```

## Quick Commands

```bash
# Update local index from all registries
openskills update

# Search for skills
openskills search "pdf"

# Install a skill
openskills install pdf-processor

# List installed skills
openskills list

# Show skill info
openskills info pdf-processor

# Remove a skill
openskills uninstall pdf-processor
```

## Learn More

- [Using the Registry](using-registry.md) - Search, install, and manage skills
- [Publishing Skills](publishing.md) - Submit skills to the public registry
- [Private Registries](private-registries.md) - Create your own registry
