//! Filesystem helpers for paths that come from requests or registries.

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// Join an untrusted relative path onto `root`, refusing anything that could
/// resolve outside it: absolute paths, `..` components, and symlinks that
/// point out of `root`.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    let rel_path = Path::new(rel);
    for component in rel_path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(Error::Validation(format!(
                    "path must stay inside the skill directory: {:?}",
                    rel
                )))
            }
        }
    }

    let joined = root.join(rel_path);

    // Resolve symlinks for whatever part of the path already exists and make
    // sure it is still under the (resolved) root.
    let canonical_root = root.canonicalize()?;
    let mut existing = joined.as_path();
    while !existing.exists() {
        match existing.parent() {
            Some(parent) => existing = parent,
            None => break,
        }
    }
    if existing.exists() {
        let resolved = existing.canonicalize()?;
        if !resolved.starts_with(&canonical_root) {
            return Err(Error::Validation(format!(
                "path must stay inside the skill directory: {:?}",
                rel
            )));
        }
    }

    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escapes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("ok.md"), "x").unwrap();

        assert!(safe_join(dir.path(), "ok.md").is_ok());
        assert!(safe_join(dir.path(), "sub/new.md").is_ok());
        for bad in ["../x", "a/../../x", "/etc/passwd", "a/../../../etc/passwd"] {
            assert!(
                safe_join(dir.path(), bad).is_err(),
                "{bad} should be rejected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_out_of_root() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
        assert!(safe_join(dir.path(), "link/secret").is_err());
    }
}
