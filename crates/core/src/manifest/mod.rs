//! The manifest, `dotfiles.toml`, at the root of a dotfiles repository: the
//! links, the tools, the setup steps, the audit rules, and manual to-dos.
//! See docs/manifest.md for the format.

mod error;
mod raw;
mod validate;

pub use error::ManifestError;

use crate::interval::Interval;
use crate::paths::Anchored;

/// The manifest file name at the repository root.
pub const FILE_NAME: &str = "dotfiles.toml";

/// A validated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Links to create under home, in order.
    pub links: Vec<Link>,
    /// Commands expected on PATH.
    pub tools: Vec<Tool>,
    /// Setup steps run after linking, in order.
    pub steps: Vec<Step>,
    /// Repository audit rules.
    pub check: CheckRules,
    /// Things only a person can do, shown by status when they apply.
    pub todos: Vec<Todo>,
    /// The watcher interval used when no choice was saved.
    pub watcher_default: Interval,
}

/// One link: `~/<target>` points at `<repo>/<source>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Path in the repository (file or folder).
    pub source: String,
    /// Path under home.
    pub target: String,
}

/// A command expected on PATH.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// The command name.
    pub command: String,
    /// Required tools stop a real init or repair; optional ones only warn.
    pub required: bool,
    /// How to get it.
    pub hint: String,
}

/// A setup step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Unique name, shown in output.
    pub name: String,
    /// What the step does.
    pub kind: StepKind,
    /// Earlier steps that must not have failed.
    pub needs: Vec<String>,
    /// Commands that must be on PATH before a real repair starts.
    pub requires: Vec<String>,
    /// Repository paths whose change makes the step due after sync brings changes in.
    pub watch: Vec<String>,
}

/// The kinds of setup step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepKind {
    /// `brew bundle --no-upgrade` on a Brewfile in the repository.
    BrewBundle {
        /// The Brewfile, relative to the repository.
        file: String,
    },
    /// Runs a script with `sh`.
    Script {
        /// The script, in the repository or `~/` under home.
        run: Anchored,
    },
    /// Installs a global npm package at the version pinned in a file.
    NpmGlobal {
        /// The npm package name.
        package: String,
        /// File holding the pinned version, relative to the repository.
        version_file: String,
        /// A command the package provides, verified after installing.
        command: Option<String>,
    },
}

impl StepKind {
    /// Commands this kind always needs.
    #[must_use]
    pub fn implied_commands(&self) -> &'static [&'static str] {
        match self {
            Self::BrewBundle { .. } => &["brew"],
            Self::Script { .. } => &["sh"],
            Self::NpmGlobal { .. } => &["npm"],
        }
    }
}

/// Repository audit rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckRules {
    /// Every folder with files must have a README.md.
    pub require_readmes: bool,
    /// Top-level folders whose files must be covered by a link source.
    pub covered: Vec<String>,
    /// Extra Brewfiles to validate (the brew-bundle steps' files always are).
    pub brewfiles: Vec<String>,
    /// Files allowed to hold a machine-specific `/Users/...` path.
    pub allow_machine_paths: Vec<Allowed>,
    /// Patterns that may appear at most a number of times in some files.
    pub limits: Vec<Limit>,
}

/// A reviewed exception to the machine-path rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    /// The file, relative to the repository.
    pub path: String,
    /// Why it may hold a machine path.
    pub reason: String,
}

/// A pattern that may occur at most `max` times in each listed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    /// Files to count in, relative to the repository.
    pub files: Vec<String>,
    /// The literal text to count.
    pub pattern: String,
    /// The most occurrences allowed.
    pub max: usize,
    /// What to do about it.
    pub message: String,
}

/// A manual to-do, shown by status on the live checkout when it applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Todo {
    /// The instruction.
    pub text: String,
    /// Only when this command is on PATH.
    pub if_command: Option<String>,
    /// Only when this path under home does not exist.
    pub unless_exists: Option<String>,
    /// Only when this run just linked this target.
    pub if_linked_now: Option<String>,
}

impl Manifest {
    /// Parses and validates manifest text.
    ///
    /// # Errors
    /// Returns the first problem found.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let raw: raw::RawManifest =
            toml::from_str(text).map_err(|e| ManifestError::Syntax(e.message().to_string()))?;
        validate::manifest(raw)
    }
}

/// The manifest `init` writes into a repository that has none.
pub const STARTER: &str = "\
# dotfiles.toml: what `dotfiles` links into your home folder and sets up.
# Reference: https://github.com/maxmartinezc/dotfiles/blob/master/docs/manifest.md
#
# Link a file or folder from your home folder with:
#   dotfiles link ~/.zshrc
# which moves it here, links it back, and adds a [[link]] entry below.
# `dotfiles unlink ~/.zshrc` puts it back and removes the entry.
#
# By hand, you can also list tools to check for, setup steps to run, and
# reminders for things only you can do:
#
# [[tool]]
# command = \"jq\"
#
# [[step]]
# name = \"Homebrew packages\"
# kind = \"brew-bundle\"
# file = \"Brewfile\"
#
# [[todo]]
# text = \"sign in to the App Store\"
";

/// The text of a `[[link]]` entry, to append to the manifest.
#[must_use]
pub fn link_entry(source: &str, target: &str) -> String {
    let quote = |s: &str| toml::Value::String(s.to_string()).to_string();
    format!(
        "\n[[link]]\nsource = {}\ntarget = {}\n",
        quote(source),
        quote(target)
    )
}

#[cfg(test)]
mod tests;
