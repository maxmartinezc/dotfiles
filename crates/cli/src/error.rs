//! Why a command refused or failed.
//!
//! Each case carries the facts a message needs; `present::errors` words it.
//! [`Error::is_usage`] tells a mistake or a refusal before any change (exit 2)
//! from a failure part way (exit 1).
use std::fmt;
use std::path::PathBuf;

use dotfiles_core::adopt::Refusal;
use dotfiles_core::audit::Finding;
use dotfiles_core::changes::Change;
use dotfiles_core::manifest::ManifestError;
use dotfiles_core::release::ReleaseRefusal;

/// A command's refusal or failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `dotfiles.toml` cannot be read.
    ManifestUnreadable {
        /// The reason.
        reason: String,
    },
    /// `dotfiles.toml` is not valid.
    Manifest(ManifestError),
    /// A real change was asked for outside the live checkout.
    NotLiveCheckout {
        /// The command.
        what: &'static str,
        /// The live checkout folder.
        live: PathBuf,
        /// This repository.
        repo: PathBuf,
        /// Its `origin` URL, if any.
        url: Option<String>,
    },
    /// A link source does not exist.
    MissingSource(PathBuf),
    /// A parent of a link target is not a folder.
    BlockedParent(PathBuf),
    /// Required tools are not on PATH.
    ToolsMissing(Vec<String>),
    /// A command a setup step needs is not on PATH.
    StepCommandMissing(String),
    /// Linking failed; this run's changes were rolled back.
    LinkFailed(String),
    /// The repository is not a Git working tree.
    NotARepo(PathBuf),
    /// The live checkout has uncommitted changes.
    Dirty {
        /// The changes.
        changes: Vec<Change>,
        /// The repository's name.
        remote: String,
    },
    /// `git fetch` failed.
    FetchFailed(String),
    /// The repository online has nothing to bring in yet (its name).
    NoUpstream(String),
    /// The default branch conflicts with local commits.
    MergeConflict {
        /// The repository's name.
        remote: String,
        /// The checkout.
        repo: PathBuf,
        /// The files changed on both sides.
        files: Vec<String>,
    },
    /// `~/.dotfiles` holds something other than a clone of the URL.
    LiveTaken {
        /// The folder.
        live: PathBuf,
        /// The URL asked for.
        url: String,
    },
    /// `git clone` failed.
    CloneFailed(String),
    /// A path cannot be linked.
    AdoptRefused {
        /// The path, as given.
        path: PathBuf,
        /// Why.
        why: Refusal,
    },
    /// Linking failed part way; everything was put back.
    AdoptFailed(String),
    /// A path cannot be unlinked.
    ReleaseRefused {
        /// The path, as given.
        path: PathBuf,
        /// Why.
        why: ReleaseRefusal,
    },
    /// A path given to `diff` that dotfiles does not manage.
    NotManaged(PathBuf),
    /// `git diff` failed.
    DiffFailed(String),
    /// Git could not throw the changes away.
    DiscardFailed(String),
    /// Unlinking failed part way; everything was put back.
    ReleaseFailed(String),
    /// `sync` found something that must never be committed.
    SyncRefused(Vec<Finding>),
    /// The commit failed.
    CommitFailed(String),
    /// The push failed.
    PushFailed(String),
    /// The watcher agent could not be set up.
    Watcher(String),
}

impl Error {
    /// True for a mistake or refusal before anything changed (exit 2).
    #[must_use]
    pub fn is_usage(&self) -> bool {
        !matches!(
            self,
            Self::LinkFailed(_)
                | Self::NotARepo(_)
                | Self::Dirty { .. }
                | Self::FetchFailed(_)
                | Self::NoUpstream(_)
                | Self::MergeConflict { .. }
                | Self::Watcher(_)
                | Self::AdoptFailed(_)
                | Self::ReleaseFailed(_)
                | Self::DiffFailed(_)
                | Self::DiscardFailed(_)
                | Self::PushFailed(_)
                | Self::CommitFailed(_)
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}
