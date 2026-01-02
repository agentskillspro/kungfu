# Using the Registry

Learn to discover, install, and manage skills from registries.

## Updating the Index

Before searching or installing, update your local index:

```bash
openskills update
```

This downloads the latest `index.db` from all configured registries.

```
Updating registries...
  ✓ openskills-public: 156 skills (12 new)
  ✓ my-private: 23 skills (2 new)
Index updated successfully.
```

## Searching Skills

### Basic Search

```bash
openskills search "calculator"
```

Output:

```
Found 3 skills matching "calculator":

  calculator [VERIFIED]
    Evaluates mathematical expressions safely.
    Registry: openskills-public

  scientific-calc [VERIFIED]
    Scientific calculator with trig, log, and constants.
    Registry: openskills-public

  matrix-calc [UNVERIFIED]
    Matrix operations and linear algebra.
    Registry: openskills-public
```

### Search Options

```bash
# Search only verified skills
openskills search "pdf" --verified

# Search in specific registry
openskills search "internal" --registry my-private

# Show more details
openskills search "api" --verbose
```

### Search Syntax

| Query | Matches |
|-------|---------|
| `calculator` | Name or description contains "calculator" |
| `"exact phrase"` | Exact phrase match |
| `tag:utility` | Skills tagged with "utility" |
| `author:acme` | Skills by author "acme" |

## Installing Skills

### Basic Install

```bash
openskills install calculator
```

Output:

```
Installing calculator...
  Downloading from openskills-public...
  Verifying package...
  ✓ Installed calculator v1.0.0

Installed to: ~/.openskills/skills/calculator/
```

### Install Options

```bash
# Install from specific registry
openskills install my-skill --registry my-private

# Install specific version
openskills install calculator@1.2.0

# Install to custom directory
openskills install calculator --skills-dir ./my-skills

# Force reinstall
openskills install calculator --force
```

### Install Multiple Skills

```bash
openskills install calculator pdf-processor json-validator
```

## Viewing Skill Information

```bash
openskills info calculator
```

Output:

```
Skill: calculator
Version: 1.0.0
Author: OpenSkills Team
License: MIT
Registry: openskills-public
Status: VERIFIED

Description:
  Evaluates mathematical expressions safely.
  Use when you need to perform calculations.

Execution Mode: wasm
Capabilities:
  - network: none
  - http: false

Installation:
  Path: ~/.openskills/skills/calculator/
  Installed: 2024-01-15 10:30:00
```

### View Content

```bash
# Show SKILL.md content
openskills info calculator --content

# Show raw SKILL.md
openskills info calculator --raw
```

## Listing Skills

### List Installed

```bash
openskills list
```

Output:

```
Installed skills:

  calculator          v1.0.0    [VERIFIED]   wasm
  pdf-processor       v2.1.0    [VERIFIED]   script
  my-custom-skill     local     [LOCAL]      script

3 skills installed
```

### List Options

```bash
# Show more details
openskills list --verbose

# List only local skills
openskills list --local

# List only registry skills
openskills list --registry
```

## Updating Skills

### Update All

```bash
openskills upgrade
```

Checks all installed skills for updates.

### Update Specific Skill

```bash
openskills upgrade calculator
```

### Check for Updates

```bash
openskills upgrade --check
```

Shows available updates without installing.

## Removing Skills

```bash
openskills uninstall calculator
```

Output:

```
Removing calculator...
  ✓ Removed calculator

Skill uninstalled.
```

### Remove Options

```bash
# Remove without confirmation
openskills uninstall calculator --yes

# Remove multiple skills
openskills uninstall calculator pdf-processor
```

## Managing Registries

### List Registries

```bash
openskills registry list
```

Output:

```
Configured registries:

  openskills-public (priority: 100)
    URL: https://raw.githubusercontent.com/openskills/openskills-registry/main
    Skills: 156
    Last sync: 2024-01-15 10:30:00

  my-private (priority: 50)
    URL: https://raw.githubusercontent.com/my-org/my-registry/main
    Skills: 23
    Last sync: 2024-01-15 10:25:00
```

### Add Registry

```bash
openskills registry add my-registry https://example.com/registry
```

Or in configuration:

```toml
[[registry]]
name = "my-registry"
url = "https://example.com/registry"
priority = 75
```

### Remove Registry

```bash
openskills registry remove my-registry
```

### Registry Status

```bash
openskills registry status
```

Shows sync status, skill counts, and last update times.

## Authentication

### For Private Registries

```bash
# Use GitHub token
openskills auth github --token ghp_xxxx
# Or: export GITHUB_TOKEN=ghp_xxxx

# Use API key for custom registry
openskills auth api-key --name my-registry --key xxxx

# Check auth status
openskills auth status
```

## Caching

Skills are cached locally after download:

```
~/.openskills/
├── cache/
│   ├── index.db              # Merged registry index
│   └── packages/             # Downloaded skill packages
│       ├── calculator-1.0.0.tar.gz
│       └── pdf-processor-2.1.0.tar.gz
└── skills/                   # Installed skills
    ├── calculator/
    └── pdf-processor/
```

### Clear Cache

```bash
openskills cache clear
```

### Cache Size

```bash
openskills cache status
```
