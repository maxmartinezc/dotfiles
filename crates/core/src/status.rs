//! What `status` reports, the to-do list, and how many problems there are.

use std::path::PathBuf;

use crate::changes::Change;
use crate::link_plan::TargetState;
use crate::manifest::Manifest;
use crate::tools::ToolsReport;
use crate::watcher::WatcherState;

/// The repository on this Mac: where, which branch, and what is not saved
/// to the repository online yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The folder.
    pub repo: PathBuf,
    /// The branch, or `None` when detached.
    pub branch: Option<String>,
    /// The branch it normally uses.
    pub default_branch: String,
    /// Each file that differs from what the repository online last saved.
    pub changes: Vec<Change>,
    /// How messages name the repository, such as `me/my-dotfiles`.
    pub remote: String,
}

/// One link and whether it is in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkStatus {
    /// The path under home.
    pub target: String,
    /// The path in the repository.
    pub source: String,
    /// What is at the target.
    pub state: LinkState,
}

/// What is at a link's target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// The link to the source.
    Linked,
    /// Nothing, or a link elsewhere: `repair` links it.
    NotLinked,
    /// A regular file or folder instead of the link, as when an app saves by
    /// writing a new file over its link.
    Replaced(Replaced),
}

impl LinkState {
    /// The state of a target found as `at`; `compare` says how a regular file
    /// there compares with the repository's copy, and runs only for one.
    #[must_use]
    pub fn of(at: &TargetState, compare: impl FnOnce() -> Replaced) -> Self {
        match at {
            TargetState::Link {
                resolves_to_source: true,
                ..
            } => Self::Linked,
            TargetState::Other => Self::Replaced(compare()),
            TargetState::Missing | TargetState::Link { .. } => Self::NotLinked,
        }
    }
}

/// The folder to link instead of `target`, a file an app saves by replacing
/// it; `None` for a file right in the home folder.
#[must_use]
pub fn folder_to_link(target: &str) -> Option<&str> {
    target.rsplit_once('/').map(|(dir, _)| dir)
}

/// How a regular file found where a link should be compares with the
/// repository's copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replaced {
    /// The same content: putting the link back loses nothing.
    Same,
    /// Different content: putting the link back would set it aside.
    Differs,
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
    /// Save this Mac's changes to the repository (or throw them away).
    Save {
        /// How many files.
        changes: usize,
    },
    /// A `[[todo]]` from the manifest.
    Manifest(String),
    /// Allow the watcher under Login Items.
    AllowWatcher,
    /// Open fresh shells and agent sessions.
    FreshSessions,
    /// A link was replaced by a regular file.
    Replaced {
        /// The path under home.
        target: String,
        /// The path in the repository.
        source: String,
        /// How it compares with the repository's copy.
        how: Replaced,
    },
}

/// What to do about each link an app replaced with a regular file.
#[must_use]
pub fn replaced(links: &[LinkStatus]) -> Vec<ManualTodo> {
    links
        .iter()
        .filter_map(|l| match l.state {
            LinkState::Replaced(how) => Some(ManualTodo::Replaced {
                target: l.target.clone(),
                source: l.source.clone(),
                how,
            }),
            LinkState::Linked | LinkState::NotLinked => None,
        })
        .collect()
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
        /// Every link of the manifest, in its order.
        links: Vec<LinkStatus>,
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
                links,
                tools,
                steps,
                watcher,
                ..
            } => {
                usize::from(links.iter().any(|l| l.state != LinkState::Linked))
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
        todos.push(ManualTodo::Save {
            changes: source.changes.len(),
        });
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
