//! This run's backup folder, `~/.dotfiles-backup/<stamp>`.

use std::fs;
use std::path::{Path, PathBuf};

/// Moves originals under the backup folder, keeping their path below home.
pub struct Backups {
    home: PathBuf,
    folder: PathBuf,
}

impl Backups {
    /// Backups for `home` in the folder named `stamp`.
    #[must_use]
    pub fn new(home: &Path, stamp: &str) -> Self {
        Self {
            home: home.to_path_buf(),
            folder: home.join(".dotfiles-backup").join(stamp),
        }
    }
}

fn remove_empty(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut empty = true;
    for e in entries.flatten() {
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if !(is_dir && remove_empty(&e.path())) {
            empty = false;
        }
    }
    empty && fs::remove_dir(dir).is_ok()
}

impl Backups {
    /// This run's backup folder.
    pub fn folder(&self) -> PathBuf {
        self.folder.clone()
    }

    /// Moves `path` into the backup folder, keeping its place under home.
    ///
    /// # Errors
    /// The file system's message.
    pub fn save(&self, path: &Path) -> Result<PathBuf, String> {
        let saved = self
            .folder
            .join(path.strip_prefix(&self.home).unwrap_or(path));
        if let Some(parent) = saved.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::rename(path, &saved).map_err(|e| format!("cannot back up {}: {e}", path.display()))?;
        Ok(saved)
    }

    /// Moves a saved file back.
    ///
    /// # Errors
    /// The file system's message.
    pub fn restore(saved: &Path, path: &Path) -> Result<(), String> {
        fs::rename(saved, path).map_err(|e| format!("cannot restore {}: {e}", path.display()))
    }

    /// Removes the backup folder when nothing was kept in it.
    pub fn tidy(&self) {
        remove_empty(&self.folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_restores_and_tidies() -> std::io::Result<()> {
        let t = tempfile::tempdir()?;
        let home = t.path();
        fs::write(home.join(".zshrc"), "old")?;
        let b = Backups::new(home, "s1");
        let saved = b
            .save(&home.join(".zshrc"))
            .map_err(std::io::Error::other)?;
        assert_eq!(saved, home.join(".dotfiles-backup/s1/.zshrc"));
        Backups::restore(&saved, &home.join(".zshrc")).map_err(std::io::Error::other)?;
        assert_eq!(fs::read_to_string(home.join(".zshrc"))?, "old");
        b.tidy();
        assert!(!b.folder().exists());
        Ok(())
    }
}
