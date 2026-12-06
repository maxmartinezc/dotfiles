//! Setup scripts, through `sh`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::Scripts;

/// Runs scripts with `sh` in the repository folder.
pub struct Sh {
    repo: PathBuf,
}

impl Sh {
    /// Scripts run from `repo`.
    #[must_use]
    pub fn new(repo: &Path) -> Self {
        Self {
            repo: repo.to_path_buf(),
        }
    }
}

impl Scripts for Sh {
    fn run(&self, script: &Path, env: &[(&str, &str)]) -> bool {
        Command::new("sh")
            .arg(script)
            .envs(env.iter().copied())
            .current_dir(&self.repo)
            .status()
            .is_ok_and(|s| s.success())
    }
}
