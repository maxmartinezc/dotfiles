//! `dotfiles unlink PATH...`: the reverse of `link`. Replace each link with
//! the file or folder it points to, remove its `[[link]]` entry, and commit.
//! Everything is checked before anything moves; a failure part way puts
//! everything back.

use std::path::PathBuf;

use dotfiles_core::manifest::Link;
use dotfiles_core::release::{self, ReleaseRefusal, without_entries};
use dotfiles_core::status::LinkState;

use super::journal::{Undo, commit_or_put_back};
use super::{Ctx, links as links_plan, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::{adopt::to_save, release as present};
use crate::system::{files, links, repo};

/// Unlinks `paths` (absolute).
///
/// # Errors
/// [`Error::ReleaseRefused`] before any change, or [`Error::ReleaseFailed`]
/// after putting everything back.
pub fn unlink(ctx: &Ctx<'_>, paths: &[PathBuf], dry: bool, out: &mut Outcome) -> Result<(), Error> {
    if !dry {
        require_live(ctx, "unlink")?;
    }
    let (home, repo) = (&ctx.place.home, &ctx.place.repo);
    let manifest = repo::manifest(repo)?;
    let mut planned: Vec<Link> = Vec::new();
    for path in paths {
        let refused = |why| Error::ReleaseRefused {
            path: path.clone(),
            why,
        };
        let link = release::plan(path, home, &manifest).map_err(refused)?;
        if links_plan::state(path, &repo.join(&link.source)) != LinkState::Linked {
            return Err(refused(ReleaseRefusal::NotItsLink(link.source)));
        }
        if !planned.contains(&link) {
            planned.push(link);
        }
    }
    if dry {
        out.append(present::would_unlink(&planned));
        return Ok(());
    }
    release_all(ctx, &planned).map_err(Error::ReleaseFailed)?;
    out.append(present::unlinked(&planned));
    out.append(to_save(&ctx.remote()));
    Ok(())
}

/// Moves each source back over its link, writes the manifest, and commits;
/// puts everything back on failure.
fn release_all(ctx: &Ctx<'_>, planned: &[Link]) -> Result<(), String> {
    let (repo, home) = (&ctx.place.repo, &ctx.place.home);
    let sources: Vec<&str> = planned.iter().map(|l| l.source.as_str()).collect();
    commit_or_put_back(ctx, &sources, &release::commit_message(planned), |undo| {
        let text = without_entries(&repo::manifest_text(repo)?, planned)
            .map_err(|e| present::edit_failed(&e))?;
        for l in planned {
            let (target, source) = (home.join(&l.target), repo.join(&l.source));
            links::unlink(&target)?;
            undo.push(Undo::MovedHome {
                target: target.clone(),
                source: source.clone(),
                link: Some(source.clone()),
            });
            files::move_to(&source, &target)?;
            files::remove_empty_parents(&source, repo);
        }
        Ok(text)
    })
}
