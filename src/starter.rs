//! Example skills written into a brand-new skills directory, so a first
//! `kungfu serve` has something to browse, run and scan.

use std::path::Path;

use crate::error::Result;

/// (relative path, contents, executable)
const FILES: &[(&str, &[u8], bool)] = &[
    (
        "summarize-changes/SKILL.md",
        include_bytes!("../starter/summarize-changes/SKILL.md"),
        false,
    ),
    (
        "hello-python/SKILL.md",
        include_bytes!("../starter/hello-python/SKILL.md"),
        false,
    ),
    (
        "hello-python/scripts/main.py",
        include_bytes!("../starter/hello-python/scripts/main.py"),
        true,
    ),
    (
        "echo-wasm/SKILL.md",
        include_bytes!("../starter/echo-wasm/SKILL.md"),
        false,
    ),
    (
        "echo-wasm/skill.json",
        include_bytes!("../starter/echo-wasm/skill.json"),
        false,
    ),
    (
        "echo-wasm/skill.wasm",
        include_bytes!("../starter/echo-wasm/skill.wasm"),
        false,
    ),
];

/// Write the example skills into `dir`. Returns how many skills were added.
pub fn seed(dir: &Path) -> Result<usize> {
    for (rel, contents, executable) in FILES {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, contents)?;
        #[cfg(unix)]
        if *executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(not(unix))]
        let _ = executable;
    }
    Ok(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_skills_load_and_scan_clean() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(seed(dir.path()).unwrap(), 3);
        for name in ["summarize-changes", "hello-python", "echo-wasm"] {
            let skill_dir = dir.path().join(name);
            crate::skill::LoadedSkill::from_dir(&skill_dir)
                .unwrap_or_else(|e| panic!("{name} does not load: {e}"));
            let scan = crate::scan::scan_skill(&skill_dir).unwrap();
            assert_eq!(
                scan.overall_status,
                crate::scan::SecurityStatus::Clean,
                "{name}: {:?}",
                scan.issues
            );
        }
    }
}
