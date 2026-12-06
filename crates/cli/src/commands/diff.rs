//! `dotfiles diff [PATH...]`: this Mac's uncommitted changes, all of them or
//! those of the given paths (home or repository paths). Changes nothing.

use std::path::PathBuf;

use dotfiles_core::changes::{self, ChangeKind};

use super::Ctx;
use crate::error::Error;
use crate::outcome::Outcome;
use crate::system::repo;

/// Shows the changes: `git diff` for changed files, then the new ones.
///
/// # Errors
/// [`Error::NotManaged`] for a path dotfiles does not manage, or a failing Git.
pub fn diff(ctx: &Ctx<'_>, paths: &[PathBuf], out: &mut Outcome) -> Result<(), Error> {
    let place = &ctx.place;
    let git = ctx.git();
    if !git.is_repo() {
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
    let (new, changed): (Vec<_>, Vec<_>) = git
        .changes()
        .into_iter()
        .filter(|c| changes::within(&c.path, &scope))
        .partition(|c| c.kind == ChangeKind::New);
    if new.is_empty() && changed.is_empty() {
        out.say("No uncommitted changes.");
        return Ok(());
    }
    if !changed.is_empty() {
        let shown: Vec<String> = scope.into_iter().filter(|s| !s.is_empty()).collect();
        git.show_diff(&shown).map_err(Error::DiffFailed)?;
    }
    if !new.is_empty() {
        out.say("New files, not shown above:");
        out.stdout
            .extend(new.iter().map(|c| format!("  {}", c.path)));
    }
    Ok(())
}
