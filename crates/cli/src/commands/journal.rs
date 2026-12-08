//! The undo journal of `link` and `unlink`, and the commit both end with: on
//! any failure every step is undone, the manifest restored, and nothing left
//! staged.

use std::path::PathBuf;

use dotfiles_core::manifest::FILE_NAME;

use super::Ctx;
use crate::system::backups::Backups;
use crate::system::{files, links, repo};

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

/// Runs `work`, which moves files (recording each step in the journal) and
/// returns the new manifest text; then writes it and commits `sources` with
/// the manifest. On any failure, puts everything back.
///
/// # Errors
/// The first failure's message.
pub fn commit_or_put_back(
    ctx: &Ctx<'_>,
    sources: &[&str],
    message: &str,
    work: impl FnOnce(&mut Vec<Undo>) -> Result<String, String>,
) -> Result<(), String> {
    let repo = &ctx.place.repo;
    let before = repo::manifest_text(repo)?;
    let mut paths = sources.to_vec();
    paths.push(FILE_NAME);
    let mut undo = Vec::new();
    let result = work(&mut undo).and_then(|text| {
        repo::write_manifest(repo, &text)?;
        ctx.git().commit(&paths, message)
    });
    if result.is_err() {
        put_back(&undo);
        let _ = repo::write_manifest(repo, &before);
        ctx.git().unstage(&paths);
    }
    result
}
