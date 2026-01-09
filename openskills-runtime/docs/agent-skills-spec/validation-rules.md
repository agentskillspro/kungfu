# Validation Rules

This document describes all validation rules applied to skill manifests, fully compatible with the Agent Skills specification.

## Overview

OpenSkills validates skill manifests in `src/skill.rs:SkillManifest::validate()`. All rules match the Agent Skills specification.

---

## Required Fields

### name `[SPEC]`

| Rule | Constraint | Error Message |
|------|------------|---------------|
| Required | Cannot be empty | `name cannot be empty` |
| Max length | 64 characters | `name must be at most 64 characters` |
| Allowed chars | `[a-z0-9-]` | `name must contain only lowercase letters, numbers, and hyphens` |
| No leading hyphen | Cannot start with `-` | `name cannot start or end with a hyphen` |
| No trailing hyphen | Cannot end with `-` | `name cannot start or end with a hyphen` |
| No consecutive hyphens | Cannot contain `--` | `name cannot contain consecutive hyphens (--)` |
| No XML tags | Cannot contain `<tag>` | `name cannot contain XML tags` |
| No reserved words | Cannot contain `anthropic` or `claude` | `name cannot contain reserved words: 'anthropic', 'claude'` |

**Valid Examples:**
```yaml
name: hello-world
name: data-analyzer-v2
name: my-skill-123
name: a
name: abcdefghijklmnopqrstuvwxyz0123456789-abcdefghijklmnopqrstuv  # 64 chars
```

**Invalid Examples:**
```yaml
name: HelloWorld           # Contains uppercase
name: my_skill             # Contains underscore
name: -my-skill            # Starts with hyphen
name: my-skill-            # Ends with hyphen
name: my--skill            # Consecutive hyphens
name: claude-helper        # Contains reserved word
name: <script>skill        # Contains XML tag
```

### description `[SPEC]`

| Rule | Constraint | Error Message |
|------|------------|---------------|
| Required | Cannot be empty | `description cannot be empty` |
| Max length | 1024 characters | `description must be at most 1024 characters` |
| No XML tags | Cannot contain `<tag>` or `</tag>` | `description cannot contain XML tags` |

**Valid Examples:**
```yaml
description: Analyzes Python code for security vulnerabilities.
description: A simple greeting skill that says hello to users.
description: Processes data and returns results in JSON format. Use when you need to transform structured data.
```

**Invalid Examples:**
```yaml
description: ""                              # Empty
description: "Use <script> tags carefully"   # Contains XML tag
description: "Very long description..."      # Over 1024 chars
```

---

## Optional Fields

### compatibility `[SPEC]`

| Rule | Constraint | Error Message |
|------|------------|---------------|
| Max length | 500 characters | `compatibility must be at most 500 characters` |

**Valid Examples:**
```yaml
compatibility: Designed for Claude Code
compatibility: Requires network access for API calls
compatibility: Works with Python 3.9+ environments
```

### license `[SPEC]`

No specific validation rules. Any string is accepted.

```yaml
license: Apache-2.0
license: MIT
license: GPL-3.0
license: See LICENSE file
```

### metadata `[SPEC]`

No specific validation rules. Accepts any key-value map.

```yaml
metadata:
  author: example-org
  version: "1.0.0"
  custom-field: "any value"
```

### allowed-tools `[SPEC]` `[EXPERIMENTAL]`

No specific validation rules. Space-delimited string.

```yaml
allowed-tools: Bash(git:*) Read Write
allowed-tools: Glob Grep
```

---

## XML Tag Detection

OpenSkills detects XML-like tags using this algorithm:

```rust
fn contains_xml_tags(s: &str) -> bool {
    // Detects patterns like <tag> or </tag>
    // where tag starts with a letter or /
}
```

**Detected as XML:**
- `<script>`
- `</div>`
- `<my-component>`
- `<a>`

**Not detected as XML:**
- `< 5` (space after `<`)
- `<123>` (starts with number)
- `a < b && c > d` (comparison operators)

---

## Implementation Reference

Validation is implemented in `src/skill.rs`:

```rust
impl SkillManifest {
    pub fn validate(&self) -> Result<()> {
        // === Name validation ===
        if self.name.is_empty() {
            return Err(Error::InvalidManifest("name cannot be empty".to_string()));
        }

        if self.name.len() > 64 {
            return Err(Error::InvalidManifest(
                "name must be at most 64 characters".to_string(),
            ));
        }

        if !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(Error::InvalidManifest(
                "name must contain only lowercase letters, numbers, and hyphens".to_string(),
            ));
        }

        if self.name.starts_with('-') || self.name.ends_with('-') {
            return Err(Error::InvalidManifest(
                "name cannot start or end with a hyphen".to_string(),
            ));
        }

        if self.name.contains("--") {
            return Err(Error::InvalidManifest(
                "name cannot contain consecutive hyphens (--)".to_string(),
            ));
        }

        if contains_xml_tags(&self.name) {
            return Err(Error::InvalidManifest(
                "name cannot contain XML tags".to_string(),
            ));
        }

        // Reserved words check
        let name_lower = self.name.to_lowercase();
        if name_lower.contains("anthropic") || name_lower.contains("claude") {
            return Err(Error::InvalidManifest(
                "name cannot contain reserved words: 'anthropic', 'claude'".to_string(),
            ));
        }

        // === Description validation ===
        if self.description.is_empty() {
            return Err(Error::InvalidManifest("description cannot be empty".to_string()));
        }

        if self.description.len() > 1024 {
            return Err(Error::InvalidManifest(
                "description must be at most 1024 characters".to_string(),
            ));
        }

        if contains_xml_tags(&self.description) {
            return Err(Error::InvalidManifest(
                "description cannot contain XML tags".to_string(),
            ));
        }

        // === Compatibility validation ===
        if let Some(ref compat) = self.compatibility {
            if compat.len() > 500 {
                return Err(Error::InvalidManifest(
                    "compatibility must be at most 500 characters".to_string(),
                ));
            }
        }

        Ok(())
    }
}
```

---

## CLI Validation

Use the OpenSkills CLI to validate skills:

```bash
# Validate a single skill
openskills validate ./my-skill

# Validate all skills in a directory
openskills validate ./skills/*
```

**Success Output:**
```
[OK] SKILL.md found
[OK] Valid YAML frontmatter
[OK] Required fields present (name, description)
[OK] Name validation passed
[OK] Description validation passed
[OK] Runtime type: script
```

**Error Output:**
```
[ERROR] Invalid manifest: name cannot contain consecutive hyphens (--)
```

---

## Comparison with Agent Skills Spec

| Rule | Agent Skills Spec | OpenSkills | Status |
|------|------------------|------------|--------|
| name: 1-64 chars | Required | Implemented | `[SPEC]` |
| name: lowercase + hyphens | Required | Implemented | `[SPEC]` |
| name: no leading hyphen | Required | Implemented | `[SPEC]` |
| name: no trailing hyphen | Required | Implemented | `[SPEC]` |
| name: no consecutive hyphens | Required | Implemented | `[SPEC]` |
| name: no XML tags | Required | Implemented | `[SPEC]` |
| name: no reserved words | Required | Implemented | `[SPEC]` |
| description: 1-1024 chars | Required | Implemented | `[SPEC]` |
| description: no XML tags | Required | Implemented | `[SPEC]` |
| compatibility: max 500 chars | Optional | Implemented | `[SPEC]` |
