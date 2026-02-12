# Using the Registry

Learn to discover, install, and manage skills from registries.

## Updating the Index

Before searching or installing, update your local index:

```bash
kungfu update
```

This downloads the latest `index.db` from all configured registries.

```
Updating registries...
  ✓ kungfu-public: 156 skills (12 new)
  ✓ my-private: 23 skills (2 new)
Index updated successfully.
```

## Searching Skills

### Basic Search

```bash
kungfu search "calculator"
```

Output:

```
Found 3 skills matching "calculator":

  calculator [VERIFIED]
    Evaluates mathematical expressions safely.
    Registry: kungfu-public

  scientific-calc [VERIFIED]
    Scientific calculator with trig, log, and constants.
    Registry: kungfu-public

  matrix-calc [UNVERIFIED]
    Matrix operations and linear algebra.
    Registry: kungfu-public
```

### Search Options

```bash
# Search only verified skills
kungfu search "pdf" --verified

# Search in specific registry
kungfu search "internal" --registry my-private

# Show more details
kungfu search "api" --verbose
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
kungfu install calculator
```

Output:

```
Installing calculator...
  Downloading from kungfu-public...
  Verifying package...
  ✓ Installed calculator v1.0.0

Installed to: ~/.kungfu/skills/calculator/
```

### Install Options

```bash
# Install from specific registry
kungfu install my-skill --registry my-private

# Install specific version
kungfu install calculator@1.2.0

# Install to custom directory
kungfu install calculator --skills-dir ./my-skills

# Force reinstall
kungfu install calculator --force
```

### Install Multiple Skills

```bash
kungfu install calculator pdf-processor json-validator
```

## Viewing Skill Information

```bash
kungfu info calculator
```

Output:

```
Skill: calculator
Version: 1.0.0
Author: KungFu Team
License: MIT
Registry: kungfu-public
Status: VERIFIED

Description:
  Evaluates mathematical expressions safely.
  Use when you need to perform calculations.

Execution Mode: wasm
Capabilities:
  - network: none
  - http: false

Installation:
  Path: ~/.kungfu/skills/calculator/
  Installed: 2024-01-15 10:30:00
```

### View Content

```bash
# Show SKILL.md content
kungfu info calculator --content

# Show raw SKILL.md
kungfu info calculator --raw
```

## Listing Skills

### List Installed

```bash
kungfu list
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
kungfu list --verbose

# List only local skills
kungfu list --local

# List only registry skills
kungfu list --registry
```

## Updating Skills

### Update All

```bash
kungfu upgrade
```

Checks all installed skills for updates.

### Update Specific Skill

```bash
kungfu upgrade calculator
```

### Check for Updates

```bash
kungfu upgrade --check
```

Shows available updates without installing.

## Removing Skills

```bash
kungfu uninstall calculator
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
kungfu uninstall calculator --yes

# Remove multiple skills
kungfu uninstall calculator pdf-processor
```

## Managing Registries

### List Registries

```bash
kungfu registry list
```

Output:

```
Configured registries:

  kungfu-public (priority: 100)
    URL: https://raw.githubusercontent.com/kungfu/kungfu-registry/main
    Skills: 156
    Last sync: 2024-01-15 10:30:00

  my-private (priority: 50)
    URL: https://raw.githubusercontent.com/my-org/my-registry/main
    Skills: 23
    Last sync: 2024-01-15 10:25:00
```

### Add Registry

```bash
kungfu registry add my-registry https://example.com/registry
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
kungfu registry remove my-registry
```

### Registry Status

```bash
kungfu registry status
```

Shows sync status, skill counts, and last update times.

## Authentication

### For Private Registries

```bash
# Use GitHub token
kungfu auth github --token ghp_xxxx
# Or: export GITHUB_TOKEN=ghp_xxxx

# Use API key for custom registry
kungfu auth api-key --name my-registry --key xxxx

# Check auth status
kungfu auth status
```

## Caching

Skills are cached locally after download:

```
~/.kungfu/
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
kungfu cache clear
```

### Cache Size

```bash
kungfu cache status
```
