//! Bringing what is new in the repository into the live checkout, for `sync`,
//! which has already fetched and saved this Mac's edits.

use super::Ctx;
use crate::error::Error;

/// Brings in the default branch: a fast-forward, or a merge that is undone on
/// a conflict. Returns HEAD from before, so the setup steps can tell what
/// changed.
///
/// # Errors
/// [`Error::MergeConflict`], after undoing the merge.
pub(super) fn pull(ctx: &Ctx<'_>, remote: &str) -> Result<Option<String>, Error> {
    let git = ctx.git();
    let before = git.head();
    let upstream = git.upstream();
    if git.fast_forward(&upstream) || git.merge(&upstream) {
        return Ok(before);
    }
    let files = git.conflicted();
    git.abort_merge();
    Err(Error::MergeConflict {
        remote: remote.to_string(),
        repo: ctx.place.repo.clone(),
        files,
    })
}
