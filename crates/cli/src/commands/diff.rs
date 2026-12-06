//! `dotfiles diff [PATH...]`: what is not saved to the repository yet, all of
//! it or for the given paths (home or repository paths). Changes nothing.

use std::collections::HashSet;
use std::path::PathBuf;

use dotfiles_core::changes::{self, ChangeKind};

use super::Ctx;
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::changes as present;
use crate::system::repo;

/// Shows the differences, then the new files Git cannot show.
///
/// # Errors
/// [`Error::NotManaged`] for a path dotfiles does not manage, or a failing Git.
pub fn diff(ctx: &Ctx<'_>, paths: &[PathBuf], out: &mut Outcome) -> Result<(), Error> {
    let git = ctx.git();
    let scope = scope(ctx, paths)?;
    let untracked: HashSet<String> = git
        .changes()
        .into_iter()
        .filter(|c| c.kind == ChangeKind::New)
        .map(|c| c.path)
        .collect();
    let (new, changed): (Vec<_>, Vec<_>) = git
        .unsaved()
        .into_iter()
        .filter(|c| changes::within(&c.path, &scope))
        .partition(|c| untracked.contains(&c.path));
    if new.is_empty() && changed.is_empty() {
        out.append(present::none(&ctx.remote()));
        return Ok(());
    }
    if !changed.is_empty() {
        let shown: Vec<String> = scope.into_iter().filter(|s| !s.is_empty()).collect();
        git.show_diff(&shown).map_err(Error::DiffFailed)?;
    }
    out.append(present::new_files(&new));
    Ok(())
}

/// The repository paths `paths` stand for (empty for all).
///
/// # Errors
/// [`Error::NotARepo`], or [`Error::NotManaged`] for a path dotfiles does not manage.
pub(super) fn scope(ctx: &Ctx<'_>, paths: &[PathBuf]) -> Result<Vec<String>, Error> {
    let place = &ctx.place;
    if !ctx.git().is_repo() {
        return Err(Error::NotARepo(place.repo.clone()));
    }
    let mut scope = Vec::new();
    if !paths.is_empty() {
        let manifest = repo::manifest(&place.repo)?;
        for p in paths {
            let found = changes::repo_path(p, &place.home, &place.repo, &manifest);
            scope.push(found.ok_or_else(|| Error::NotManaged(p.clone()))?);
        }
    }
    Ok(scope)
}
