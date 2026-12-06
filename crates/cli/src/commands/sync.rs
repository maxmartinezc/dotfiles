//! `dotfiles sync`: show the commits only this Mac has, and push them to
//! `origin` once you say yes.

use super::{Ctx, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::sync as present;

/// Lists the unpushed commits, asks, and pushes on a yes.
///
/// # Errors
/// A refusal outside the live checkout, [`Error::Behind`] when `origin` has
/// commits to pull first, or a failed fetch or push.
pub fn sync(ctx: &Ctx<'_>, out: &mut Outcome) -> Result<(), Error> {
    require_live(ctx, "sync")?;
    let git = ctx.git();
    if !git.is_repo() {
        return Err(Error::NotARepo(ctx.place.repo.clone()));
    }
    git.fetch().map_err(Error::FetchFailed)?;
    let default = git.default_branch();
    let upstream = format!("origin/{default}");
    let has_upstream = git.has_ref(&upstream);
    if let Some(n @ 1..) = has_upstream.then(|| git.behind(&upstream)).flatten() {
        return Err(Error::Behind {
            upstream,
            commits: n,
        });
    }
    let commits = if has_upstream {
        git.log(&format!("{upstream}..HEAD"))
    } else {
        git.log("HEAD")
    };
    out.append(present::pending(&commits, git.dirty().len()));
    if commits.is_empty() {
        return Ok(());
    }
    let n = commits.len() as u64;
    if !ctx.ext.prompt.confirm(&present::question(n, &upstream)) {
        out.say("Nothing was pushed.");
        return Ok(());
    }
    git.push(&default).map_err(Error::PushFailed)?;
    out.append(present::pushed(n, &upstream));
    Ok(())
}
