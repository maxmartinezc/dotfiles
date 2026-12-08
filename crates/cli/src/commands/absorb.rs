//! Taking linked entries into a folder that `link` is adding. Their files come
//! back into the folder in the home folder, so the folder can then move into
//! the repository whole and be linked once. A file an app saved by replacing
//! its link is kept, and the repository's older copy goes to the backup.

use std::path::{Path, PathBuf};

use dotfiles_core::link_plan::TargetState;
use dotfiles_core::manifest::Link;

use super::Ctx;
use crate::system::backups::Backups;
use crate::system::{files, links};

/// What is at an entry's place in the home folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inner {
    /// Its link, as `repair` made it.
    Linked,
    /// A regular file or folder: an app replaced the link. `differs` when it
    /// is not the same as the repository's copy.
    Replaced {
        /// Not the same as the repository's copy.
        differs: bool,
    },
    /// Nothing.
    Missing,
}

/// What is at `link`'s place in the home folder.
#[must_use]
pub fn inner(ctx: &Ctx<'_>, link: &Link) -> Inner {
    let (target, source) = paths(ctx, link);
    match links::state(&target, &source) {
        TargetState::Link {
            resolves_to_source: true,
            ..
        } => Inner::Linked,
        // A link elsewhere is replaced by the repository's copy, like `repair`.
        TargetState::Missing | TargetState::Link { .. } => Inner::Missing,
        TargetState::Other => Inner::Replaced {
            differs: !files::same_content(&target, &source),
        },
    }
}

fn paths(ctx: &Ctx<'_>, link: &Link) -> (PathBuf, PathBuf) {
    (
        ctx.place.home.join(&link.target),
        ctx.place.repo.join(&link.source),
    )
}

/// Whether the repository's folder `source` (at `folder`) holds only the
/// entries the new folder link takes in, so nothing else would be lost.
#[must_use]
pub fn only_taken_in(folder: &Path, source: &str, absorbs: &[Link]) -> bool {
    files::walk(folder).iter().all(|e| {
        let path = format!("{source}/{}", e.rel);
        absorbs
            .iter()
            .any(|l| path == l.source || path.starts_with(&format!("{}/", l.source)))
    })
}

/// One step taken, to undo it.
pub enum Undo {
    /// The repository's copy moved into home, where the link was (if any).
    MovedHome {
        /// The place in home.
        target: PathBuf,
        /// The place in the repository.
        source: PathBuf,
        /// Where the link there pointed, if one was there.
        link: Option<PathBuf>,
    },
    /// The repository's copy went to the backup.
    SavedAway {
        /// Where it is now.
        saved: PathBuf,
        /// Where it was.
        source: PathBuf,
    },
}

/// A kept file whose older repository copy is in the backup.
pub struct Kept {
    /// The path under home.
    pub target: String,
    /// The repository's older copy, now in the backup.
    pub saved: PathBuf,
}

/// Takes in every entry of `absorbs`, then removes the folder `source` from
/// the repository, which must be empty by then. Each step is added to `undo`.
///
/// # Errors
/// The file system's message.
pub fn take_in(
    ctx: &Ctx<'_>,
    absorbs: &[Link],
    source: &Path,
    backups: &Backups,
    undo: &mut Vec<Undo>,
) -> Result<Vec<Kept>, String> {
    let mut kept = Vec::new();
    for link in absorbs {
        let state = inner(ctx, link);
        let (target, inner_source) = paths(ctx, link);
        if let Inner::Replaced { differs } = state {
            let saved = backups.save_as(&inner_source, Path::new(&link.target))?;
            undo.push(Undo::SavedAway {
                saved: saved.clone(),
                source: inner_source,
            });
            if differs {
                kept.push(Kept {
                    target: link.target.clone(),
                    saved,
                });
            }
            continue;
        }
        let link = match links::state(&target, &inner_source) {
            TargetState::Link { dest, .. } => {
                links::unlink(&target)?;
                Some(dest)
            }
            _ => None,
        };
        files::move_to(&inner_source, &target)?;
        undo.push(Undo::MovedHome {
            target,
            source: inner_source,
            link,
        });
    }
    if source.exists() && !files::remove_empty(source) {
        return Err(format!("{} still holds other files", source.display()));
    }
    Ok(kept)
}

/// Undoes `undo`, last step first.
pub fn put_back(undo: &[Undo]) {
    for step in undo.iter().rev() {
        match step {
            Undo::MovedHome {
                target,
                source,
                link,
            } => {
                let _ = files::move_to(target, source);
                if let Some(dest) = link {
                    let _ = links::link(dest, target);
                }
            }
            Undo::SavedAway { saved, source } => {
                let _ = Backups::restore(saved, source);
            }
        }
    }
}
