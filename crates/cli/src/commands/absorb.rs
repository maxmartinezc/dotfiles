//! Taking linked entries into a folder that `link` is adding. Their files come
//! back into the folder in the home folder, so the folder can then move into
//! the repository whole and be linked once. A file an app saved by replacing
//! its link is kept, and the repository's older copy goes to the backup.
//! Every step goes into `link`'s undo journal.

use std::path::{Path, PathBuf};

use dotfiles_core::adopt;
use dotfiles_core::link_plan::TargetState;
use dotfiles_core::manifest::Link;
use dotfiles_core::status::{LinkState, Replaced};

use super::journal::Undo;
use super::{Ctx, links as plan_links};
use crate::system::backups::Backups;
use crate::system::{files, links};

/// What is at `link`'s place in the home folder.
#[must_use]
pub fn inner(ctx: &Ctx<'_>, link: &Link) -> LinkState {
    let (target, source) = paths(ctx, link);
    plan_links::state(&target, &source)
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
    absorbs: &[(Link, LinkState)],
    source: &Path,
    backups: &Backups,
    undo: &mut Vec<Undo>,
) -> Result<Vec<Kept>, String> {
    let mut kept = Vec::new();
    for (link, inner) in absorbs {
        let (target, inner_source) = paths(ctx, link);
        if let LinkState::Replaced(how) = inner {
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
