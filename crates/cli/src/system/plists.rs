//! launchd agent plists in `~/Library/LaunchAgents`.

use std::fs;
use std::path::{Path, PathBuf};

/// The agent plists under a home folder.
pub struct Plists {
    folder: PathBuf,
}

impl Plists {
    /// The plists under `home`.
    #[must_use]
    pub fn new(home: &Path) -> Self {
        Self {
            folder: home.join("Library/LaunchAgents"),
        }
    }

    /// Where the plist of `label` lives.
    #[must_use]
    pub fn path(&self, label: &str) -> PathBuf {
        self.folder.join(format!("{label}.plist"))
    }

    /// The plist's text; a plist that is there but unreadable reads as empty.
    #[must_use]
    pub fn read(&self, label: &str) -> Option<String> {
        let path = self.path(label);
        fs::symlink_metadata(&path)
            .ok()
            .map(|_| fs::read_to_string(&path).unwrap_or_default())
    }

    /// Writes the plist of `label`.
    ///
    /// # Errors
    /// The file system's message.
    pub fn write(&self, label: &str, text: &str) -> Result<(), String> {
        fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        fs::write(self.path(label), text).map_err(|e| e.to_string())
    }

    /// Removes the plist of `label`, if any.
    pub fn remove(&self, label: &str) {
        let _ = fs::remove_file(self.path(label));
    }
}
