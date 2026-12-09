//! Skill management operations (CRUD)
//!
//! This module provides utilities for creating, updating, and deleting skills,
//! including validation of skill names and paths.

use crate::error::{Error, Result};
use std::path::Path;

/// Maximum length for skill names
pub const MAX_SKILL_NAME_LENGTH: usize = 64;

/// Maximum file size for scripts (1 MB)
pub const MAX_SCRIPT_SIZE: usize = 1024 * 1024;

/// Maximum file size for WASM modules (10 MB)
pub const MAX_WASM_SIZE: usize = 10 * 1024 * 1024;

/// WASM magic bytes
pub const WASM_MAGIC: &[u8] = b"\0asm";

/// Validates a skill name according to KungFu format rules.
///
/// Rules:
/// - 1-64 characters
/// - Lowercase letters, numbers, and hyphens only
/// - Must start with a letter or number
/// - Cannot start or end with a hyphen
/// - Cannot contain consecutive hyphens
pub fn validate_skill_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::Validation("Skill name cannot be empty".into()));
    }

    if name.len() > MAX_SKILL_NAME_LENGTH {
        return Err(Error::Validation(format!(
            "Skill name must be at most {} characters",
            MAX_SKILL_NAME_LENGTH
        )));
    }

    // Check for valid characters
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(Error::Validation(
            "Skill name must contain only lowercase letters, numbers, and hyphens".into(),
        ));
    }

    // Must start with letter or number
    if let Some(first) = name.chars().next() {
        if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
            return Err(Error::Validation(
                "Skill name must start with a letter or number".into(),
            ));
        }
    }

    // Cannot start or end with hyphen
    if name.starts_with('-') || name.ends_with('-') {
        return Err(Error::Validation(
            "Skill name cannot start or end with a hyphen".into(),
        ));
    }

    // Cannot contain consecutive hyphens
    if name.contains("--") {
        return Err(Error::Validation(
            "Skill name cannot contain consecutive hyphens".into(),
        ));
    }

    Ok(())
}

/// Validates a path within a skill directory.
///
/// This prevents directory traversal attacks and restricts paths to allowed locations.
///
/// Rules:
/// - No path traversal (no "..")
/// - No absolute paths
/// - No null bytes
/// - No hidden files (starting with ".")
/// - Must be within allowed directories (scripts/, resources/, or root files)
pub fn validate_skill_path(path: &str) -> Result<()> {
    // No empty paths
    if path.is_empty() {
        return Err(Error::InvalidPath("Path cannot be empty".into()));
    }

    // No path traversal
    if path.contains("..") {
        return Err(Error::InvalidPath(
            "Path traversal (..) is not allowed".into(),
        ));
    }

    // No absolute paths
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(Error::InvalidPath("Absolute paths are not allowed".into()));
    }

    // No null bytes
    if path.contains('\0') {
        return Err(Error::InvalidPath(
            "Null bytes are not allowed in paths".into(),
        ));
    }

    // Check each component for hidden files
    for component in path.split(['/', '\\']) {
        if component.starts_with('.') && component != "." {
            return Err(Error::InvalidPath("Hidden files are not allowed".into()));
        }
    }

    // Validate allowed paths
    let allowed_prefixes = ["scripts/", "resources/"];
    let allowed_root_files = [
        "SKILL.md",
        "REFERENCE.md",
        "skill.json",
        "skill.wasm",
        "README.md",
    ];

    let is_allowed = allowed_prefixes
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || allowed_root_files.contains(&path);

    if !is_allowed {
        return Err(Error::InvalidPath(format!(
            "Path '{}' is not in an allowed location. Allowed: scripts/*, resources/*, or root files (SKILL.md, skill.json, etc.)",
            path
        )));
    }

    Ok(())
}

/// Validates file content based on file type.
pub fn validate_file_content(path: &str, content: &[u8]) -> Result<()> {
    // Check file size limits
    let max_size = if path.ends_with(".wasm") {
        MAX_WASM_SIZE
    } else {
        MAX_SCRIPT_SIZE
    };

    if content.len() > max_size {
        return Err(Error::FileTooLarge(content.len(), max_size));
    }

    // Validate WASM magic bytes
    if path.ends_with(".wasm") && !content.starts_with(WASM_MAGIC) {
        return Err(Error::InvalidFileType(
            "Invalid WASM file: missing magic bytes".into(),
        ));
    }

    Ok(())
}

/// Generate SKILL.md content from manifest data.
///
/// Creates a valid Claude Skills format SKILL.md with YAML frontmatter.
pub fn generate_skill_md(
    name: &str,
    description: &str,
    version: Option<&str>,
    input_schema: Option<&serde_json::Value>,
    output_schema: Option<&serde_json::Value>,
    instructions: &str,
) -> String {
    let mut content = String::from("---\n");
    content.push_str(&format!("name: {}\n", name));

    // Escape description if it contains special characters
    if description.contains(':') || description.contains('#') || description.contains('\n') {
        content.push_str(&format!(
            "description: |\n  {}\n",
            description.replace('\n', "\n  ")
        ));
    } else {
        content.push_str(&format!("description: {}\n", description));
    }

    if let Some(version) = version.filter(|v| !v.trim().is_empty()) {
        content.push_str(&format!("version: \"{}\"\n", version.replace('"', "")));
    }

    // Add input_schema if provided
    if let Some(schema) = input_schema {
        if !schema.is_null() {
            if let Ok(yaml) = serde_yaml::to_string(schema) {
                content.push_str("input_schema:\n");
                // Indent the YAML (skip the first "---\n" line that serde_yaml adds)
                for line in yaml.lines() {
                    if line != "---" {
                        content.push_str(&format!("  {}\n", line));
                    }
                }
            }
        }
    }

    // Add output_schema if provided
    if let Some(schema) = output_schema {
        if !schema.is_null() {
            if let Ok(yaml) = serde_yaml::to_string(schema) {
                content.push_str("output_schema:\n");
                for line in yaml.lines() {
                    if line != "---" {
                        content.push_str(&format!("  {}\n", line));
                    }
                }
            }
        }
    }

    content.push_str("---\n\n");
    content.push_str(instructions);

    // Ensure file ends with newline
    if !content.ends_with('\n') {
        content.push('\n');
    }

    content
}

/// Count files recursively in a directory.
pub fn count_files_recursive(path: &Path) -> Result<usize> {
    let mut count = 0;

    if path.is_file() {
        return Ok(1);
    }

    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let entry_path = entry.path();

            if entry_path.is_file() {
                count += 1;
            } else if entry_path.is_dir() {
                count += count_files_recursive(&entry_path)?;
            }
        }
    }

    Ok(count)
}

/// List all files in a skill directory with metadata.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileInfo {
    pub path: String,
    pub size: u64,
    pub file_type: String,
}

pub fn list_skill_files(skill_path: &Path) -> Result<Vec<FileInfo>> {
    let mut files = Vec::new();
    collect_files(skill_path, skill_path, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn collect_files(base: &Path, current: &Path, files: &mut Vec<FileInfo>) -> Result<()> {
    if current.is_dir() {
        for entry in std::fs::read_dir(current)? {
            let entry = entry?;
            let path = entry.path();
            collect_files(base, &path, files)?;
        }
    } else if current.is_file() {
        let relative_path = current
            .strip_prefix(base)
            .map_err(|e| Error::Internal(e.to_string()))?;

        let metadata = std::fs::metadata(current)?;
        let file_type = get_file_type(current);

        files.push(FileInfo {
            path: relative_path.to_string_lossy().to_string(),
            size: metadata.len(),
            file_type,
        });
    }

    Ok(())
}

fn get_file_type(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some("md") => "markdown".to_string(),
        Some("json") => "json".to_string(),
        Some("yaml") | Some("yml") => "yaml".to_string(),
        Some("py") => "python".to_string(),
        Some("sh") | Some("bash") => "shell".to_string(),
        Some("js") => "javascript".to_string(),
        Some("ts") => "typescript".to_string(),
        Some("rs") => "rust".to_string(),
        Some("wasm") => "wasm".to_string(),
        Some(ext) => ext.to_string(),
        None => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_skill_name_valid() {
        assert!(validate_skill_name("my-skill").is_ok());
        assert!(validate_skill_name("skill123").is_ok());
        assert!(validate_skill_name("a").is_ok());
        assert!(validate_skill_name("demo-echo").is_ok());
    }

    #[test]
    fn test_validate_skill_name_invalid() {
        assert!(validate_skill_name("").is_err());
        assert!(validate_skill_name("-invalid").is_err());
        assert!(validate_skill_name("invalid-").is_err());
        assert!(validate_skill_name("Invalid").is_err());
        assert!(validate_skill_name("my--skill").is_err());
        assert!(validate_skill_name("my skill").is_err());
        assert!(validate_skill_name("my_skill").is_err());
    }

    #[test]
    fn test_validate_skill_path_valid() {
        assert!(validate_skill_path("SKILL.md").is_ok());
        assert!(validate_skill_path("skill.json").is_ok());
        assert!(validate_skill_path("scripts/main.py").is_ok());
        assert!(validate_skill_path("resources/data.json").is_ok());
    }

    #[test]
    fn test_validate_skill_path_invalid() {
        assert!(validate_skill_path("").is_err());
        assert!(validate_skill_path("../etc/passwd").is_err());
        assert!(validate_skill_path("/etc/passwd").is_err());
        assert!(validate_skill_path(".hidden").is_err());
        assert!(validate_skill_path("random/file.txt").is_err());
    }

    #[test]
    fn test_generate_skill_md() {
        let content = generate_skill_md(
            "test-skill",
            "A test skill",
            Some("2.1.0"),
            None,
            None,
            "# Test Skill\n\nThis is a test.",
        );

        assert!(content.contains("name: test-skill"));
        assert!(content.contains("version: \"2.1.0\""));
        let (manifest, _) = crate::skill::parse_frontmatter(&content).unwrap();
        assert_eq!(manifest.declared_version().as_deref(), Some("2.1.0"));
        assert!(content.contains("description: A test skill"));
        assert!(content.contains("# Test Skill"));
    }
}
