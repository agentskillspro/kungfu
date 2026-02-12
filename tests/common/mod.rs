//! Common test utilities

use std::fs;
use std::path::Path;

/// Create a SKILL.md content with YAML frontmatter (Claude Skills format)
pub fn create_skill_md(name: &str) -> String {
    format!(
        r#"---
name: {}
description: Test skill for {}

runtime:
  type: wasm
  module: skill.wasm
  timeout_ms: 5000
  max_memory_mb: 64

capabilities:
  network: none
  http: false
  env_vars: []

input_schema:
  type: object
  properties:
    message:
      type: string
  required:
    - message
---

# {}

A test skill for integration testing.

## Usage

Send a message to echo back.
"#,
        name, name, name
    )
}

/// Set up a test skill directory with SKILL.md (Claude Skills format)
pub fn setup_test_skill(dir: &Path, name: &str) {
    let skill_dir = dir.join(name);
    fs::create_dir_all(&skill_dir).unwrap();

    // Create SKILL.md with YAML frontmatter
    fs::write(skill_dir.join("SKILL.md"), create_skill_md(name)).unwrap();
}
