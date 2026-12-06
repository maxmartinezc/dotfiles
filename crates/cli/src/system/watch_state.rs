//! The watcher's saved choice and last notification, in `~/.local/state/dotfiles-watch`.

use std::fs;
use std::path::{Path, PathBuf};

/// The preference and last-announced files under a home folder.
pub struct WatchState {
    folder: PathBuf,
}

impl WatchState {
    /// The state folder under `home`.
    #[must_use]
    pub fn new(home: &Path) -> Self {
        Self {
            folder: home.join(".local/state/dotfiles-watch"),
        }
    }

    fn read(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.folder.join(name))
            .ok()
            .map(|t| t.trim().to_string())
    }

    fn write(&self, name: &str, value: &str) -> Result<(), String> {
        fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        fs::write(self.folder.join(name), format!("{value}\n")).map_err(|e| e.to_string())
    }
}

impl WatchState {
    /// The saved choice, as text.
    pub fn preference(&self) -> Option<String> {
        self.read("preference")
    }
    /// Saves the choice.
    ///
    /// # Errors
    /// The file system's message.
    pub fn save_preference(&self, value: &str) -> Result<(), String> {
        self.write("preference", value)
    }
    /// The fingerprint last announced.
    pub fn notified(&self) -> Option<String> {
        self.read("notified")
    }
    /// Remembers the fingerprint announced.
    pub fn save_notified(&self, fingerprint: &str) {
        let _ = self.write("notified", fingerprint);
    }
    /// Forgets the last announcement.
    pub fn clear_notified(&self) {
        let _ = fs::remove_file(self.folder.join("notified"));
    }
}
