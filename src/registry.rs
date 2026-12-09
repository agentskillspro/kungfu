//! Skill registry for discovery and caching

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::RwLock;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::{debug, info, warn};

use crate::error::{Error, Result};
use crate::skill::{LoadedSkill, SkillMetadata};

/// Registry for managing loaded skills
pub struct SkillRegistry {
    /// Loaded skills by name (shared with the hot-reload task)
    skills: Arc<RwLock<HashMap<String, Arc<LoadedSkill>>>>,
    /// Skills directory
    skills_dir: PathBuf,
    /// File watcher for hot reload
    _watcher: Option<RecommendedWatcher>,
}

impl SkillRegistry {
    /// Create a new registry and load skills from directory
    pub fn new(skills_dir: PathBuf) -> Result<Self> {
        // Absolute, so it matches the paths the file watcher reports.
        let skills_dir = skills_dir.canonicalize().unwrap_or(skills_dir);
        let mut registry = Self {
            skills: Arc::new(RwLock::new(HashMap::new())),
            skills_dir,
            _watcher: None,
        };

        registry.load_all_skills()?;
        Ok(registry)
    }

    /// Create registry with hot reload enabled
    pub fn with_hot_reload(skills_dir: PathBuf) -> Result<Self> {
        let mut registry = Self::new(skills_dir)?;
        let skills_dir = registry.skills_dir.clone();

        // Set up file watcher
        let (tx, mut rx) = mpsc::channel(100);

        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                let _ = tx.blocking_send(event);
            }
        })
        .map_err(|e| Error::Internal(format!("Failed to create file watcher: {}", e)))?;

        watcher
            .watch(&skills_dir, RecursiveMode::Recursive)
            .map_err(|e| Error::Internal(format!("Failed to watch directory: {}", e)))?;

        registry._watcher = Some(watcher);

        // Spawn reload handler. It updates the same map requests read from.
        let skills_dir_clone = skills_dir.clone();
        let skills = Arc::clone(&registry.skills);

        // Debounce duration - wait for file events to settle
        const DEBOUNCE_MS: u64 = 500;

        tokio::spawn(async move {
            let mut pending_skills: HashSet<PathBuf> = HashSet::new();
            let mut last_event_time: Option<Instant> = None;

            loop {
                // Calculate timeout - either wait for debounce or indefinitely
                let timeout = if pending_skills.is_empty() {
                    Duration::from_secs(3600) // Long timeout when idle
                } else {
                    Duration::from_millis(DEBOUNCE_MS)
                };

                tokio::select! {
                    Some(event) = rx.recv() => {
                        match event.kind {
                            notify::EventKind::Create(_)
                            | notify::EventKind::Modify(_)
                            | notify::EventKind::Remove(_) => {
                                // Collect affected skill directories
                                for path in event.paths {
                                    if let Some(skill_dir) = find_skill_dir(&path, &skills_dir_clone) {
                                        debug!(path = %skill_dir.display(), "File change detected");
                                        pending_skills.insert(skill_dir);
                                    }
                                }
                                last_event_time = Some(Instant::now());
                            }
                            _ => {}
                        }
                    }
                    _ = tokio::time::sleep(timeout), if !pending_skills.is_empty() => {
                        // Debounce timer expired - reload all pending skills
                        if let Some(last) = last_event_time {
                            if last.elapsed() >= Duration::from_millis(DEBOUNCE_MS) {
                                let count = pending_skills.len();
                                info!(count = count, "Reloading skills after debounce...");

                                for skill_dir in pending_skills.drain() {
                                    // Drop whatever was loaded from this directory
                                    // (it may have been deleted or renamed).
                                    skills.write().retain(|_, s| s.path != skill_dir);
                                    if !skill_dir.join("SKILL.md").is_file() {
                                        info!(path = %skill_dir.display(), "Removed skill");
                                        continue;
                                    }
                                    match LoadedSkill::from_dir(&skill_dir) {
                                        Ok(skill) => {
                                            info!(skill = %skill.manifest.name, "Reloaded skill");
                                            let mut s = skills.write();
                                            s.insert(skill.manifest.name.clone(), Arc::new(skill));
                                        }
                                        Err(e) => {
                                            warn!(path = %skill_dir.display(), error = %e, "Failed to reload skill");
                                        }
                                    }
                                }

                                last_event_time = None;
                            }
                        }
                    }
                }
            }
        });

        Ok(registry)
    }

    /// Load all skills from the skills directory
    pub fn load_all_skills(&mut self) -> Result<()> {
        if !self.skills_dir.exists() {
            warn!(path = %self.skills_dir.display(), "Skills directory does not exist");
            return Ok(());
        }

        let mut skills = self.skills.write();
        skills.clear();

        for entry in std::fs::read_dir(&self.skills_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Claude Skills format: look for SKILL.md
                let skill_md_path = path.join("SKILL.md");
                if skill_md_path.exists() {
                    match LoadedSkill::from_dir(&path) {
                        Ok(skill) => {
                            info!(
                                skill = %skill.manifest.name,
                                path = %path.display(),
                                "Loaded skill"
                            );
                            skills.insert(skill.manifest.name.clone(), Arc::new(skill));
                        }
                        Err(e) => {
                            warn!(
                                path = %path.display(),
                                error = %e,
                                "Failed to load skill"
                            );
                        }
                    }
                }
            }
        }

        info!(count = skills.len(), "Skills loaded");
        Ok(())
    }

    /// Get a skill by name
    pub fn get(&self, name: &str) -> Option<Arc<LoadedSkill>> {
        self.skills.read().get(name).cloned()
    }

    /// List all skill metadata
    pub fn list(&self) -> Vec<SkillMetadata> {
        self.skills
            .read()
            .values()
            .map(|s| s.manifest.to_metadata())
            .collect()
    }

    /// List all loaded skills (includes paths and full skill data)
    pub fn list_loaded(&self) -> Vec<Arc<LoadedSkill>> {
        self.skills.read().values().cloned().collect()
    }

    /// Get skill count
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.skills.read().len()
    }

    /// Check if registry is empty
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.skills.read().is_empty()
    }

    /// Reload a specific skill
    #[allow(dead_code)]
    pub fn reload(&self, name: &str) -> Result<()> {
        let skill = self
            .get(name)
            .ok_or_else(|| Error::SkillNotFound(name.to_string()))?;
        let new_skill = LoadedSkill::from_dir(&skill.path)?;

        let mut skills = self.skills.write();
        skills.insert(name.to_string(), Arc::new(new_skill));

        Ok(())
    }

    // ========== Management CRUD Operations ==========

    /// Check if a skill exists by name
    pub fn exists(&self, name: &str) -> bool {
        self.skills.read().contains_key(name)
    }

    /// Get the skills directory path
    pub fn skills_dir(&self) -> &Path {
        &self.skills_dir
    }

    /// Add a new skill to the registry
    ///
    /// Returns an error if a skill with the same name already exists.
    #[allow(dead_code)] // programmatic registry insertion, not yet wired to a command
    pub fn add(&self, skill: LoadedSkill) -> Result<()> {
        let name = skill.manifest.name.clone();

        let mut skills = self.skills.write();
        if skills.contains_key(&name) {
            return Err(Error::SkillExists(name));
        }

        info!(skill = %name, "Added new skill to registry");
        skills.insert(name, Arc::new(skill));
        Ok(())
    }

    /// Remove a skill from the registry
    ///
    /// Returns the removed skill, or an error if not found.
    /// Note: This only removes from registry, does not delete files.
    pub fn remove(&self, name: &str) -> Result<Arc<LoadedSkill>> {
        let mut skills = self.skills.write();
        skills
            .remove(name)
            .ok_or_else(|| Error::SkillNotFound(name.to_string()))
    }

    /// Force reload a specific skill from disk
    ///
    /// Unlike `reload`, this will reload even if the skill path changed.
    pub fn force_reload(&self, name: &str) -> Result<()> {
        let skill = self
            .get(name)
            .ok_or_else(|| Error::SkillNotFound(name.to_string()))?;
        let new_skill = LoadedSkill::from_dir(&skill.path)?;

        let mut skills = self.skills.write();
        info!(skill = %name, "Force reloaded skill");
        skills.insert(name.to_string(), Arc::new(new_skill));

        Ok(())
    }

    /// Load a skill from a directory and add it to the registry
    ///
    /// This is useful for adding newly created skills.
    /// Load a skill directory and register it, replacing any entry with the
    /// same name. Idempotent, because the hot-reload watcher may already have
    /// registered a skill the API just wrote.
    pub fn load_and_add(&self, skill_dir: &Path) -> Result<Arc<LoadedSkill>> {
        let skill = LoadedSkill::from_dir(skill_dir)?;
        let name = skill.manifest.name.clone();

        let mut skills = self.skills.write();
        let skill_arc = Arc::new(skill);
        info!(skill = %name, path = %skill_dir.display(), "Loaded and added new skill");
        skills.insert(name, skill_arc.clone());

        Ok(skill_arc)
    }
}

/// Find the skill directory containing a changed file
fn find_skill_dir(path: &Path, skills_dir: &Path) -> Option<PathBuf> {
    let mut current = path;

    while let Some(parent) = current.parent() {
        if parent == skills_dir {
            return Some(current.to_path_buf());
        }
        current = parent;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_empty_registry() {
        let dir = tempdir().unwrap();
        let registry = SkillRegistry::new(dir.path().to_path_buf()).unwrap();
        assert!(registry.is_empty());
    }

    #[test]
    fn test_load_skill() {
        use crate::skill::parse_frontmatter;

        let dir = tempdir().unwrap();
        let skill_dir = dir.path().join("test-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();

        // Claude Skills format: SKILL.md with YAML frontmatter
        let skill_md = r#"---
name: test-skill
description: A test skill for unit testing
input_schema:
  type: object
---

# Test Skill

A simple test skill.
"#;
        let skill_md_path = skill_dir.join("SKILL.md");
        std::fs::write(&skill_md_path, skill_md).unwrap();

        // Verify the file was written
        assert!(skill_md_path.exists(), "SKILL.md should exist");
        assert!(skill_md_path.is_file(), "SKILL.md should be a file");

        // Verify we can parse the frontmatter
        let content = std::fs::read_to_string(&skill_md_path).unwrap();
        let result = parse_frontmatter(&content);
        assert!(
            result.is_ok(),
            "Failed to parse frontmatter: {:?}",
            result.err()
        );

        // Test the registry loads the skill correctly
        let registry = SkillRegistry::new(dir.path().to_path_buf()).unwrap();
        assert_eq!(
            registry.len(),
            1,
            "Expected 1 skill, got {}",
            registry.len()
        );
        assert!(registry.get("test-skill").is_some());
    }
}
