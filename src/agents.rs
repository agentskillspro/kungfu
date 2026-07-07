//! Agent directory discovery and skill scanning
//!
//! This module provides functionality to discover skills across multiple
//! AI agent skill directories (Claude Code, Cursor, Windsurf, Aider, Codex, etc.)
//!
//! Directory Priority (checked in order):
//! 1. ./.agent/skills/ (project universal)
//! 2. ~/.agent/skills/ (global universal)
//! 3. ./.claude/skills/ (project Claude)
//! 4. ~/.claude/skills/ (global Claude)
//! 5. ~/.kungfu/skills/ (KungFu package manager)

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{AgentConfig, AgentScope, AgentType};
use crate::error::{Error, Result};

/// Information about a discovered skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSkill {
    /// Skill name (directory name)
    pub name: String,
    /// Skill description from SKILL.md frontmatter
    pub description: String,
    /// Full path to skill directory
    pub path: String,
    /// Whether the skill has scripts
    pub has_scripts: bool,
    /// Whether the skill has WASM module
    pub has_wasm: bool,
    /// Version from SKILL.md (if specified)
    pub version: Option<String>,
    /// Author from SKILL.md (if specified)
    pub author: Option<String>,
}

/// Information about an agent directory with scan results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Agent name
    pub name: String,
    /// Agent type
    pub agent_type: String,
    /// Skills directory path (as configured)
    pub skills_dir: String,
    /// Expanded path (with ~ resolved)
    pub expanded_path: Option<String>,
    /// Scope (project or global)
    pub scope: String,
    /// Whether this agent is enabled
    pub enabled: bool,
    /// Number of skills found
    pub skill_count: usize,
    /// Last scan timestamp (ISO 8601)
    pub last_scan: Option<String>,
    /// Whether the directory exists
    pub exists: bool,
}

/// Agent discovery manager
pub struct AgentManager {
    /// Configured agents
    agents: Vec<AgentConfig>,
    /// Current working directory for resolving project paths
    cwd: PathBuf,
}

// Several accessors are part of the AgentManager API used by the (deferred)
// agent-scoped skill work and are not all wired into the CLI/server yet.
#[allow(dead_code)]
impl AgentManager {
    /// Create a new agent manager with the given configuration
    pub fn new(agents: Vec<AgentConfig>) -> Self {
        Self {
            agents,
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }

    /// Create a new agent manager with default agent configurations
    pub fn with_defaults() -> Self {
        Self::new(AgentConfig::defaults())
    }

    /// Set the current working directory for resolving project paths
    pub fn set_cwd(&mut self, cwd: PathBuf) {
        self.cwd = cwd;
    }

    /// Get the current working directory
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// Expand path with ~ and relative path resolution
    fn expand_path(&self, skills_dir: &str) -> Option<PathBuf> {
        if skills_dir.starts_with("~/") {
            dirs::home_dir().map(|home| home.join(&skills_dir[2..]))
        } else if skills_dir.starts_with("~") {
            dirs::home_dir()
        } else if skills_dir.starts_with("./") || !skills_dir.starts_with('/') {
            // Relative path - resolve from cwd
            Some(self.cwd.join(skills_dir))
        } else {
            Some(PathBuf::from(skills_dir))
        }
    }

    /// List all configured agents with their status
    pub fn list_agents(&self) -> Vec<AgentInfo> {
        self.agents
            .iter()
            .map(|agent| {
                let expanded = self.expand_path(&agent.skills_dir);
                let exists = expanded.as_ref().map(|p| p.exists()).unwrap_or(false);
                let skill_count = if exists {
                    self.count_skills_in_dir(expanded.as_ref().unwrap())
                        .unwrap_or(0)
                } else {
                    0
                };

                AgentInfo {
                    name: agent.name.clone(),
                    agent_type: format!("{:?}", agent.agent_type).to_lowercase(),
                    skills_dir: agent.skills_dir.clone(),
                    expanded_path: expanded.map(|p| p.to_string_lossy().to_string()),
                    scope: format!("{:?}", agent.scope).to_lowercase(),
                    enabled: agent.enabled,
                    skill_count,
                    last_scan: Some(chrono::Utc::now().to_rfc3339()),
                    exists,
                }
            })
            .collect()
    }

    /// Get a specific agent by name
    pub fn get_agent(&self, name: &str) -> Option<&AgentConfig> {
        self.agents.iter().find(|a| a.name == name)
    }

    /// Add a new agent configuration
    pub fn add_agent(&mut self, agent: AgentConfig) -> Result<()> {
        // Check for duplicate name
        if self.agents.iter().any(|a| a.name == agent.name) {
            return Err(Error::Validation(format!(
                "Agent '{}' already exists",
                agent.name
            )));
        }
        self.agents.push(agent);
        Ok(())
    }

    /// Remove an agent by name
    pub fn remove_agent(&mut self, name: &str) -> Result<()> {
        let idx = self
            .agents
            .iter()
            .position(|a| a.name == name)
            .ok_or_else(|| Error::Internal(format!("Agent '{}' not found", name)))?;
        self.agents.remove(idx);
        Ok(())
    }

    /// Count skills in a directory
    fn count_skills_in_dir(&self, dir: &Path) -> Result<usize> {
        let mut count = 0;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let skill_md = path.join("SKILL.md");
                    if skill_md.exists() {
                        count += 1;
                    }
                }
            }
        }
        Ok(count)
    }

    /// Scan an agent directory for skills
    pub fn scan_agent(&self, name: &str) -> Result<Vec<DiscoveredSkill>> {
        let agent = self
            .get_agent(name)
            .ok_or_else(|| Error::Internal(format!("Agent '{}' not found", name)))?;

        if !agent.enabled {
            return Ok(Vec::new());
        }

        let dir = self
            .expand_path(&agent.skills_dir)
            .ok_or_else(|| Error::Internal("Could not expand path".to_string()))?;

        self.scan_directory(&dir)
    }

    /// Scan a directory for skills
    pub fn scan_directory(&self, dir: &Path) -> Result<Vec<DiscoveredSkill>> {
        let mut skills = Vec::new();

        if !dir.exists() {
            return Ok(skills);
        }

        let entries = fs::read_dir(dir)
            .map_err(|e| Error::Internal(format!("Failed to read directory: {}", e)))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let skill_md = path.join("SKILL.md");
                if skill_md.exists() {
                    if let Ok(skill) = self.parse_skill(&path) {
                        skills.push(skill);
                    }
                }
            }
        }

        // Sort by name
        skills.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(skills)
    }

    /// Parse a skill directory
    fn parse_skill(&self, dir: &Path) -> Result<DiscoveredSkill> {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let skill_md_path = dir.join("SKILL.md");
        let content = fs::read_to_string(&skill_md_path)
            .map_err(|e| Error::Internal(format!("Failed to read SKILL.md: {}", e)))?;

        // Parse frontmatter
        let (description, version, author) = self.parse_frontmatter(&content);

        // Check for scripts
        let scripts_dir = dir.join("scripts");
        let has_scripts = scripts_dir.exists()
            && fs::read_dir(&scripts_dir)
                .map(|d| d.count() > 0)
                .unwrap_or(false);

        // Check for WASM
        let has_wasm = dir.join("skill.wasm").exists();

        Ok(DiscoveredSkill {
            name,
            description,
            path: dir.to_string_lossy().to_string(),
            has_scripts,
            has_wasm,
            version,
            author,
        })
    }

    /// Parse YAML frontmatter from SKILL.md
    fn parse_frontmatter(&self, content: &str) -> (String, Option<String>, Option<String>) {
        let default_desc = "No description".to_string();

        // Check for YAML frontmatter
        if !content.starts_with("---") {
            return (default_desc, None, None);
        }

        // Find closing ---
        let rest = &content[3..];
        let end_idx = match rest.find("---") {
            Some(idx) => idx,
            None => return (default_desc, None, None),
        };

        let frontmatter = &rest[..end_idx];

        let mut description = None;
        let mut version = None;
        let mut author = None;

        for line in frontmatter.lines() {
            let line = line.trim();
            if let Some(value) = line.strip_prefix("description:") {
                description = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            } else if let Some(value) = line.strip_prefix("version:") {
                version = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            } else if let Some(value) = line.strip_prefix("author:") {
                author = Some(
                    value
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string(),
                );
            }
        }

        (description.unwrap_or(default_desc), version, author)
    }

    /// Scan all enabled agents and return all discovered skills
    pub fn scan_all(&self) -> Vec<(String, Vec<DiscoveredSkill>)> {
        let mut results = Vec::new();

        // Sort by priority (descending)
        let mut sorted_agents: Vec<_> = self.agents.iter().collect();
        sorted_agents.sort_by_key(|a| std::cmp::Reverse(a.priority));

        for agent in sorted_agents {
            if agent.enabled {
                if let Ok(skills) = self.scan_agent(&agent.name) {
                    if !skills.is_empty() {
                        results.push((agent.name.clone(), skills));
                    }
                }
            }
        }

        results
    }

    /// Get agents list
    pub fn agents(&self) -> &[AgentConfig] {
        &self.agents
    }

    /// Get mutable agents list
    pub fn agents_mut(&mut self) -> &mut Vec<AgentConfig> {
        &mut self.agents
    }
}

/// Create an AgentConfig for a custom directory
pub fn create_custom_agent(name: &str, skills_dir: &str) -> AgentConfig {
    AgentConfig {
        name: name.to_string(),
        agent_type: AgentType::Custom,
        skills_dir: skills_dir.to_string(),
        scope: AgentScope::Global, // Custom is always global scope
        enabled: true,
        priority: 40, // Lower than built-in agents
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn create_test_skill(dir: &Path, name: &str, description: &str) {
        let skill_dir = dir.join(name);
        fs::create_dir_all(&skill_dir).unwrap();

        let skill_md = format!(
            r#"---
name: {}
description: {}
version: "1.0.0"
---

# {}

Instructions for this skill.
"#,
            name, description, name
        );

        fs::write(skill_dir.join("SKILL.md"), skill_md).unwrap();
    }

    #[test]
    fn test_scan_directory() {
        let temp = TempDir::new().unwrap();
        let skills_dir = temp.path().join("skills");
        fs::create_dir_all(&skills_dir).unwrap();

        create_test_skill(&skills_dir, "skill-a", "First skill");
        create_test_skill(&skills_dir, "skill-b", "Second skill");

        let manager = AgentManager::with_defaults();
        let skills = manager.scan_directory(&skills_dir).unwrap();

        assert_eq!(skills.len(), 2);
        assert_eq!(skills[0].name, "skill-a");
        assert_eq!(skills[0].description, "First skill");
        assert_eq!(skills[1].name, "skill-b");
    }

    #[test]
    fn test_parse_frontmatter() {
        let manager = AgentManager::with_defaults();

        let content = r#"---
name: test-skill
description: A test skill
version: "2.0.0"
author: Test Author
---

# Test Skill
"#;

        let (desc, version, author) = manager.parse_frontmatter(content);
        assert_eq!(desc, "A test skill");
        assert_eq!(version, Some("2.0.0".to_string()));
        assert_eq!(author, Some("Test Author".to_string()));
    }

    #[test]
    fn test_custom_agent() {
        let agent = create_custom_agent("my-custom", "/path/to/skills");
        assert_eq!(agent.name, "my-custom");
        assert_eq!(agent.agent_type, AgentType::Custom);
        assert_eq!(agent.skills_dir, "/path/to/skills");
    }
}
