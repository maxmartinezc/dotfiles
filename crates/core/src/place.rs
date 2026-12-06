//! The folders a command works on, and what may happen there.

use std::path::PathBuf;

/// The repository and home folder a command works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The dotfiles repository.
    pub repo: PathBuf,
    /// The home folder to link into.
    pub home: PathBuf,
    /// True for the user's real home; false for `--home DIR`.
    pub real_home: bool,
    /// True when `repo` is the live checkout `~/.dotfiles`.
    pub live_checkout: bool,
}

impl Place {
    /// The live checkout's folder name under home.
    pub const LIVE_DIR: &'static str = ".dotfiles";

    /// The live checkout under this home.
    #[must_use]
    pub fn live_dir(&self) -> PathBuf {
        self.home.join(Self::LIVE_DIR)
    }

    /// True for a development copy on the real home: a real change must run
    /// on the live checkout instead.
    #[must_use]
    pub fn is_development_copy(&self) -> bool {
        self.real_home && !self.live_checkout
    }

    /// True when this run touches the Mac itself: setup steps, launchd, and the
    /// to-do list. False on an alternate home, which only gets links and files.
    #[must_use]
    pub fn sets_up_mac(&self) -> bool {
        self.real_home
    }
}
