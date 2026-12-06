//! The outside programs tests cannot run for real: Homebrew, npm, setup
//! scripts, launchd, notifications, and PATH lookups. Each is a trait with
//! the real implementation beside it and an in-memory fake for tests.

mod brew;
#[cfg(test)]
pub mod fakes;
mod launchd;
mod notifier;
mod npm;
mod prompt;
mod scripts;
mod tools;

use std::path::Path;

pub use brew::BrewCli;
pub use launchd::{Launchctl, Unmanaged};
pub use notifier::Osascript;
pub use npm::NpmCli;
pub use prompt::Terminal;
pub use scripts::Sh;
pub use tools::PathTools;

/// Finds commands on PATH.
pub trait Tools {
    /// True when `command` is an executable on PATH.
    fn found(&self, command: &str) -> bool;
}

/// Homebrew bundles.
pub trait Homebrew {
    /// True when everything in the Brewfile is installed.
    fn satisfied(&self, brewfile: &Path) -> bool;
    /// Installs what is missing, without upgrades; its output goes to the terminal.
    fn install(&self, brewfile: &Path) -> bool;
}

/// Global npm packages.
pub trait Npm {
    /// The installed version of `package`.
    fn installed(&self, package: &str) -> Option<String>;
    /// Installs `package@version`.
    fn install(&self, package: &str, version: &str) -> bool;
}

/// Setup scripts.
pub trait Scripts {
    /// Runs `script` with `sh` in the repository, with extra `env`.
    fn run(&self, script: &Path, env: &[(&str, &str)]) -> bool;
}

/// launchd, for the watcher agent.
pub trait Launchd {
    /// Whether the agent `label` is loaded; `None` when launchd is not managed
    /// here (an alternate home).
    fn loaded(&self, label: &str) -> Option<bool>;
    /// Loads the agent from `plist`; `Ok(false)` when launchd is not managed here.
    ///
    /// # Errors
    /// launchctl's message.
    fn load(&self, label: &str, plist: &Path) -> Result<bool, String>;
    /// Unloads the agent, if loaded.
    fn unload(&self, label: &str);
}

/// Desktop notifications.
pub trait Notifier {
    /// Shows a notification.
    ///
    /// # Errors
    /// Why it could not be shown.
    fn notify(&self, title: &str, subtitle: &str, message: &str) -> Result<(), String>;
}

/// Questions to the person at the keyboard.
pub trait Prompt {
    /// Asks `question` and returns true only for a yes.
    fn confirm(&self, question: &str) -> bool;
    /// Asks `question` and returns the answer, trimmed (empty when none).
    fn ask(&self, question: &str) -> String;
}

/// The outside programs, chosen by `main`.
#[derive(Clone, Copy)]
pub struct External<'a> {
    /// PATH lookups.
    pub tools: &'a dyn Tools,
    /// Homebrew.
    pub homebrew: &'a dyn Homebrew,
    /// npm.
    pub npm: &'a dyn Npm,
    /// Setup scripts.
    pub scripts: &'a dyn Scripts,
    /// launchd.
    pub launchd: &'a dyn Launchd,
    /// Notifications.
    pub notifier: &'a dyn Notifier,
    /// Questions.
    pub prompt: &'a dyn Prompt,
}
