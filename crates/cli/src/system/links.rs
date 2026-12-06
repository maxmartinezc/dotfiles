//! Symbolic links under home: what is at a target, and making or removing links.

use std::fs;
use std::path::{Path, PathBuf};

use dotfiles_core::link_plan::{TargetState, points_into_checkout};
use dotfiles_core::manifest::FILE_NAME;

/// True when something (a file, folder, or link, even a broken one) is at `path`.
#[must_use]
pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// A folder holds a dotfiles checkout: its manifest, or the old shell tool's files.
fn is_checkout(dir: &Path) -> bool {
    dir.join(FILE_NAME).is_file()
        || (dir.join("dotfiles.sh").is_file() && dir.join("links.txt").is_file())
}

/// The first parent of `target` below `home` that is there but not a folder.
#[must_use]
pub fn blocked_parent(target: &Path, home: &Path) -> Option<PathBuf> {
    target
        .ancestors()
        .skip(1)
        .take_while(|p| *p != home && *p != Path::new("/"))
        // `exists` without following, `is_dir` following: a link to a folder is fine.
        .find(|p| exists(p) && !p.is_dir())
        .map(Path::to_path_buf)
}

/// What is at `target`, judged against the `source` it should link to.
#[must_use]
pub fn state(target: &Path, source: &Path) -> TargetState {
    let Ok(meta) = fs::symlink_metadata(target) else {
        return TargetState::Missing;
    };
    if !meta.file_type().is_symlink() {
        return TargetState::Other;
    }
    let dest = fs::read_link(target).unwrap_or_default();
    let resolves = match (fs::canonicalize(target), fs::canonicalize(source)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    TargetState::Link {
        into_checkout: points_into_checkout(&dest, is_checkout),
        dest,
        resolves_to_source: resolves,
    }
}

/// Links `target` to `source`, creating its parent folders.
///
/// # Errors
/// What could not be created.
pub fn link(source: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    std::os::unix::fs::symlink(source, target)
        .map_err(|e| format!("cannot link {}: {e}", target.display()))
}

/// Removes the link at `target`; refuses anything that is not a link.
///
/// # Errors
/// When it is not a link or cannot be removed.
pub fn unlink(target: &Path) -> Result<(), String> {
    match fs::symlink_metadata(target) {
        Ok(m) if m.file_type().is_symlink() => {
            fs::remove_file(target).map_err(|e| format!("cannot remove {}: {e}", target.display()))
        }
        _ => Err(format!("{} is not a link", target.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_judges_and_unlinks() -> std::io::Result<()> {
        let t = tempfile::tempdir()?;
        let root = t.path().canonicalize()?;
        let (source, target) = (root.join("repo/a"), root.join("home/.config/a"));
        fs::create_dir_all(root.join("repo"))?;
        fs::write(&source, "x")?;
        fs::write(root.join("repo").join(FILE_NAME), "")?;
        assert_eq!(state(&target, &source), TargetState::Missing);
        link(&source, &target).map_err(std::io::Error::other)?;
        assert!(matches!(
            state(&target, &source),
            TargetState::Link {
                resolves_to_source: true,
                into_checkout: true,
                ..
            }
        ));
        unlink(&target).map_err(std::io::Error::other)?;
        assert!(!exists(&target));
        fs::write(root.join("home/.config/f"), "")?;
        let blocked = blocked_parent(&root.join("home/.config/f/x"), &root.join("home"));
        assert_eq!(blocked, Some(root.join("home/.config/f")));
        Ok(())
    }
}
