//! `dotfiles discard [PATH...]`: throw away edits not saved to the repository
//! yet, all of them or for the given paths, after one confirmation. What
//! `link` and `unlink` recorded stays.

use std::path::PathBuf;

use dotfiles_core::changes::{self, Change, ChangeKind};

use super::{Ctx, diff, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::changes as present;

/// Lists the edits, asks, and puts the files back as last recorded.
///
/// # Errors
/// A refusal (outside the live checkout, or a path dotfiles does not manage),
/// or a failing Git.
pub fn discard(ctx: &Ctx<'_>, paths: &[PathBuf], out: &mut Outcome) -> Result<(), Error> {
    require_live(ctx, "discard")?;
    let scope = diff::scope(ctx, paths)?;
    let git = ctx.git();
    let edits: Vec<_> = git
        .changes()
        .into_iter()
        .filter(|c| changes::within(&c.path, &scope))
        .collect();
    if edits.is_empty() {
        out.say("Nothing to throw away.");
        return Ok(());
    }
    out.append(present::to_discard(&edits));
    if !ctx.ext.prompt.confirm(present::DISCARD_QUESTION) {
        out.say("Nothing was changed.");
        return Ok(());
    }
    let (new, edited): (Vec<String>, Vec<String>) =
        (paths_of(&edits, true), paths_of(&edits, false));
    git.discard(&edited, &new).map_err(Error::DiscardFailed)?;
    out.append(present::discarded(edits.len()));
    Ok(())
}

/// The paths of the new files (`new`), or of the others.
fn paths_of(edits: &[Change], new: bool) -> Vec<String> {
    edits
        .iter()
        .filter(|c| (c.kind == ChangeKind::New) == new)
        .map(|c| c.path.clone())
        .collect()
}
