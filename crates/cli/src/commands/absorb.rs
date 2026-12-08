//! Taking linked entries into a folder that `link` is adding. Their files come
//! back into the folder in the home folder, so the folder can then move into
//! the repository whole and be linked once. A file an app saved by replacing
//! its link is kept, and the repository's older copy goes to the backup.
//! Every step goes into one undo journal, which `link` also uses for its own
//! moves.

use std::path::{Path, PathBuf};

use dotfiles_core::adopt;
use dotfiles_core::link_plan::TargetState;
use dotfiles_core::manifest::Link;
use dotfiles_core::status::Replaced;

use super::{Ctx, links as plan_links};
use crate::system::backups::Backups;
use crate::system::{files, links};

/// What is at an entry's place in the home folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inner {
    /// Its link: the repository's copy comes back into the folder.
    Linked,
    /// Nothing, or a link elsewhere: the repository's copy goes there too.
    Missing,
    /// A regular file or folder: an app replaced the link.
    Replaced(Replaced),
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
        TargetState::Other => Inner::Replaced(plan_links::compare(&target, &source)),
        TargetState::Missing | TargetState::Link { .. } => Inner::Missing,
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
    let in_repo: Vec<String> = files::names(folder)
        .into_iter()
        .map(|rel| format!("{source}/{rel}"))
        .collect();
    adopt::only_absorbed(&in_repo, absorbs)
}

/// One step taken, to undo it.
pub enum Undo {
    /// A repository copy moved into home, where a link pointed to `link`.
    MovedHome {
        /// The place in home.
        target: PathBuf,
        /// The place in the repository.
        source: PathBuf,
        /// Where the link there pointed, if one was there.
        link: Option<PathBuf>,
    },
    /// A repository copy went to the backup.
    SavedAway {
        /// Where it is now.
        saved: PathBuf,
        /// Where it was.
        source: PathBuf,
    },
    /// `link` moved `target` into the repository at `source` and linked it.
    Adopted {
        /// The place in home.
        target: PathBuf,
        /// The place in the repository.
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

/// Takes in every entry of `absorbs` (with what is at each, as previewed),
/// then removes the folder `source` from the repository, which must be empty
/// by then. Each step is added to `undo`.
///
/// # Errors
/// The file system's message.
pub fn take_in(
    ctx: &Ctx<'_>,
    absorbs: &[(Link, Inner)],
    source: &Path,
    backups: &Backups,
    undo: &mut Vec<Undo>,
) -> Result<Vec<Kept>, String> {
    let mut kept = Vec::new();
    for (link, inner) in absorbs {
        let (target, inner_source) = paths(ctx, link);
        if let Inner::Replaced(how) = inner {
            let saved = backups.save_as(&inner_source, Path::new(&link.target))?;
            undo.push(Undo::SavedAway {
                saved: saved.clone(),
                source: inner_source,
            });
            if *how == Replaced::Differs {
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
            TargetState::Missing | TargetState::Other => None,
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
            Undo::Adopted { target, source } => {
                let _ = links::unlink(target);
                let _ = files::move_to(source, target);
            }
        }
    }
}
