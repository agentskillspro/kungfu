//! Filesystem helpers for paths that come from requests or registries.

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// Join an untrusted relative path onto `root`, refusing anything that could
/// resolve outside it: absolute paths, `..` components, and symlinks.
///
/// Every component under `root` is checked with `symlink_metadata`, so a
/// symlink is rejected whether or not its target exists (a dangling link
/// would otherwise let a later write create a file anywhere). Skills have no
/// need for symlinks; packages that contain them are rejected at install.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    let reject = || {
        Error::Validation(format!(
            "path must stay inside the skill directory: {:?}",
            rel
        ))
    };

    let mut joined = root.to_path_buf();
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(part) => {
                joined.push(part);
                match std::fs::symlink_metadata(&joined) {
                    Ok(meta) if meta.file_type().is_symlink() => return Err(reject()),
                    _ => {}
                }
            }
            Component::CurDir => {}
            _ => return Err(reject()),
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
    fn rejects_dangling_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("not-created-yet");
        std::os::unix::fs::symlink(&target, dir.path().join("file")).unwrap();
        assert!(safe_join(dir.path(), "file").is_err());
        assert!(!target.exists());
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
