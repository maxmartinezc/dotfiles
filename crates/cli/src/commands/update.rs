//! `dotfiles update`: pull the default branch into the live checkout, then install.

use super::{Ctx, install, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::update as present;

/// How the pull went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// Nothing new.
    UpToDate,
    /// Fast-forwarded.
    FastForwarded,
    /// Merged into local commits.
    Merged,
}

/// What the pull did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulled {
    /// HEAD before the pull.
    pub before: Option<String>,
    /// The repository's name.
    pub remote: String,
    /// How many files it brought in.
    pub changes: usize,
    /// How.
    pub pull: Pull,
}

/// Pulls, then installs; with `all_steps`, every step runs.
///
/// # Errors
/// A refusal (development copy, not a repository, uncommitted changes) or a
/// failed fetch or merge (aborted).
pub fn update(ctx: &Ctx<'_>, all_steps: bool, out: &mut Outcome) -> Result<(), Error> {
    let pulled = pull(ctx)?;
    out.append(present::pulled(&pulled));
    let since = pulled.before.filter(|_| !all_steps);
    install::install(
        ctx,
        &install::Options {
            since,
            ..install::Options::default()
        },
        out,
    )
}

/// Fetches and brings in the default branch: fast-forward, or a merge that
/// is undone on a conflict.
///
/// # Errors
/// A refusal (development copy, not a repository, uncommitted changes) or a
/// failed fetch or merge (aborted).
pub(super) fn pull(ctx: &Ctx<'_>) -> Result<Pulled, Error> {
    require_live(ctx, "update")?;
    let repo = ctx.place.repo.clone();
    let git = ctx.git();
    if !git.is_repo() {
        return Err(Error::NotARepo(repo));
    }
    let remote = ctx.remote();
    let changes = git.changes();
    if !changes.is_empty() {
        return Err(Error::Dirty { changes, remote });
    }
    let before = git.head();
    let upstream = git.upstream();
    git.fetch().map_err(Error::FetchFailed)?;
    if !git.has_ref(&upstream) {
        return Err(Error::NoUpstream(remote));
    }
    let incoming = git.incoming().len();
    let pull = if git.behind(&upstream) == Some(0) {
        Pull::UpToDate
    } else if git.fast_forward(&upstream) {
        Pull::FastForwarded
    } else if git.merge(&upstream) {
        Pull::Merged
    } else {
        let files = git.conflicted();
        git.abort_merge();
        return Err(Error::MergeConflict {
            remote,
            repo,
            files,
        });
    };
    Ok(Pulled {
        before,
        remote,
        changes: incoming,
        pull,
    })
}
