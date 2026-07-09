# Registry Overview

The KungFu Registry is a system for discovering, sharing, and distributing skills.

## What is a Registry?

A registry is a repository that hosts skill packages. It provides:

- **Skill Index** - SQLite database with skill metadata
- **Skill Packages** - Directories containing SKILL.md and optional WASM/scripts
- **Verification** - Trust indicators for reviewed skills

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                      KungFu Runtime                         │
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
│ kungfu-     │  │  my-org/        │  │  my-private/    │
│ registry        │  │  skills-repo    │  │  internal       │
│ (public)        │  │  (org)          │  │  (private)      │
└─────────────────┘  └─────────────────┘  └─────────────────┘
```

## Public Registry

The official public registry at [kungfu/kungfu-registry](https://github.com/claudeskillspro/kungfu-registry):

| Resource | URL |
|----------|-----|
| Repository | `github.com/claudeskillspro/kungfu-registry` |
| Index | `raw.githubusercontent.com/.../index.db` |
| Skills | `raw.githubusercontent.com/.../skills/{name}/` |

### Default Configuration

The public registry is configured by default:

```toml
[[registry]]
name = "kungfu-public"
url = "https://raw.githubusercontent.com/kungfu/kungfu-registry/main"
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
kungfu search "calculator" --verified

# Show verification status
kungfu info calculator
```

## Quick Commands

```bash
# Update local index from all registries
kungfu update

# Search for skills
kungfu search "pdf"

# Install a skill
kungfu install pdf-processor

# List installed skills
kungfu list

# Show skill info
kungfu info pdf-processor

# Remove a skill
kungfu uninstall pdf-processor
```

## Learn More

- [Using the Registry](using-registry.md) - Search, install, and manage skills
- [Publishing Skills](publishing.md) - Submit skills to the public registry
- [Private Registries](private-registries.md) - Create your own registry
