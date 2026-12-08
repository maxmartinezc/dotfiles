//! This run's backup folder, `~/.dotfiles-backup/<stamp>`.

use std::fs;
use std::path::{Path, PathBuf};

use super::files::remove_empty;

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
        self.save_as(path, path.strip_prefix(&self.home).unwrap_or(path))
    }

    /// Moves `path` into the backup folder at `place`, a path below home.
    ///
    /// # Errors
    /// The file system's message.
    pub fn save_as(&self, path: &Path, place: &Path) -> Result<PathBuf, String> {
        let saved = self.folder.join(place);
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
