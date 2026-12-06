//! What `status` reports, the to-do list, and how many problems there are.

use std::path::PathBuf;

use crate::changes::Change;
use crate::manifest::Manifest;
use crate::tools::ToolsReport;
use crate::watcher::{Unpushed, WatcherState};

/// The repository: where, which branch, how many uncommitted changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The repository.
    pub repo: PathBuf,
    /// The branch, or `None` when detached.
    pub branch: Option<String>,
    /// Uncommitted changes.
    pub changes: Vec<Change>,
    /// Commits not on the remote yet.
    pub unpushed: Unpushed,
}

/// A Brewfile's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrewState {
    /// `brew` is not on PATH.
    NoHomebrew,
    /// Every entry is installed.
    Satisfied,
    /// Something is missing.
    NotSatisfied,
}

/// A checkable step's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepState {
    /// A Homebrew bundle.
    Brew {
        /// The Brewfile.
        file: String,
        /// Its state.
        state: BrewState,
    },
    /// A pinned npm package.
    Npm {
        /// The pinned version, or why the pin cannot be read.
        pinned: Result<String, String>,
        /// The installed version.
        installed: Option<String>,
        /// True when the installed version is the pin and its command is there.
        ok: bool,
    },
}

/// One step's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepStatus {
    /// The step's name.
    pub name: String,
    /// Its state.
    pub state: StepState,
}

impl StepStatus {
    /// True when the step is as wanted.
    #[must_use]
    pub fn ok(&self) -> bool {
        match &self.state {
            StepState::Brew { state, .. } => *state == BrewState::Satisfied,
            StepState::Npm { ok, .. } => *ok,
        }
    }
}

/// Something only a person can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualTodo {
    /// Commit or discard the live checkout's changes.
    Commit {
        /// How many.
        dirty: usize,
        /// The checkout.
        repo: PathBuf,
    },
    /// Push the commits that are only on this Mac.
    Push {
        /// How many.
        commits: u64,
    },
    /// A `[[todo]]` from the manifest.
    Manifest(String),
    /// Allow the watcher under Login Items.
    AllowWatcher,
    /// Open fresh shells and agent sessions.
    FreshSessions,
}

/// The status of this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusReport {
    /// The repository is a development copy; the live files use another.
    DevelopmentCopy {
        /// The repository.
        source: Source,
        /// The live checkout.
        live: PathBuf,
    },
    /// The live checkout, or an alternate home.
    Machine {
        /// The repository.
        source: Source,
        /// How many links the manifest has.
        links: usize,
        /// Targets not linked yet.
        not_linked: Vec<String>,
        /// The tools, when the manifest lists any.
        tools: Option<ToolsReport>,
        /// The checkable steps, or `None` on an alternate home.
        steps: Option<Vec<StepStatus>>,
        /// The watcher.
        watcher: WatcherState,
        /// What is left to do by hand.
        todos: Vec<ManualTodo>,
    },
}

impl StatusReport {
    /// How many things are not right.
    #[must_use]
    pub fn problems(&self) -> usize {
        match self {
            Self::DevelopmentCopy { .. } => 0,
            Self::Machine {
                not_linked,
                tools,
                steps,
                watcher,
                ..
            } => {
                usize::from(!not_linked.is_empty())
                    + tools.as_ref().map_or(0, |t| t.missing_required().len())
                    + steps.iter().flatten().filter(|s| !s.ok()).count()
                    + usize::from(!watcher.ok())
            }
        }
    }
}

/// What the current run changed, for the to-do list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunFacts {
    /// Targets linked in this run.
    pub linked_now: Vec<String>,
    /// True when this run wrote the watcher agent.
    pub watch_changed: bool,
}

/// The things only a person can do. `found` says whether a command is on
/// PATH; `exists` whether a path under home exists.
#[must_use]
pub fn todos(
    manifest: &Manifest,
    source: &Source,
    facts: &RunFacts,
    found: impl Fn(&str) -> bool,
    exists: impl Fn(&str) -> bool,
) -> Vec<ManualTodo> {
    let mut todos = Vec::new();
    if !source.changes.is_empty() {
        todos.push(ManualTodo::Commit {
            dirty: source.changes.len(),
            repo: source.repo.clone(),
        });
    }
    if let Unpushed::Commits(n @ 1..) = source.unpushed {
        todos.push(ManualTodo::Push { commits: n });
    }
    todos.extend(
        manifest
            .todos
            .iter()
            .filter(|t| t.if_command.as_deref().is_none_or(&found))
            .filter(|t| t.unless_exists.as_deref().is_none_or(|x| !exists(x)))
            .filter(|t| {
                t.if_linked_now
                    .as_ref()
                    .is_none_or(|x| facts.linked_now.contains(x))
            })
            .map(|t| ManualTodo::Manifest(t.text.clone())),
    );
    if facts.watch_changed {
        todos.push(ManualTodo::AllowWatcher);
    }
    if !facts.linked_now.is_empty() {
        todos.push(ManualTodo::FreshSessions);
    }
    todos
}

#[cfg(test)]
mod tests;
