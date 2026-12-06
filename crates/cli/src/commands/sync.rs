//! `dotfiles sync`: commit this Mac's changes, bring in what the other Macs
//! pushed (installing it), and push, in one go after one confirmation.

use dotfiles_core::audit::{self, RepoFile};
use dotfiles_core::changes::{self, Change, ChangeKind};

use super::{Ctx, install, require_live, update};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::{sync as present, update as present_update};
use crate::system::repo;

/// What a sync would do.
pub struct Plan {
    /// The uncommitted changes to commit.
    pub changes: Vec<Change>,
    /// Commits on `origin` to bring in, newest first.
    pub incoming: Vec<String>,
    /// Commits only this Mac has, newest first.
    pub outgoing: Vec<String>,
    /// Such as `origin/main`.
    pub upstream: String,
}

/// Shows the plan, asks once, then commits, brings in, and pushes.
///
/// # Errors
/// A refusal (outside the live checkout, or a secret in a change), or a
/// failed fetch, commit, merge (undone), install, or push.
pub fn sync(ctx: &Ctx<'_>, out: &mut Outcome) -> Result<(), Error> {
    require_live(ctx, "sync")?;
    if !ctx.git().is_repo() {
        return Err(Error::NotARepo(ctx.place.repo.clone()));
    }
    let plan = plan(ctx)?;
    if plan.changes.is_empty() && plan.incoming.is_empty() && plan.outgoing.is_empty() {
        out.say("Nothing to sync.");
        return Ok(());
    }
    out.append(present::plan(&plan));
    if !ctx.ext.prompt.confirm(present::QUESTION) {
        out.say("Nothing was changed.");
        return Ok(());
    }
    if !plan.changes.is_empty() {
        commit(ctx, &plan.changes, out)?;
    }
    if !plan.incoming.is_empty() {
        let pulled = update::pull(ctx)?;
        out.append(present_update::pulled(&pulled));
        let since = pulled.before;
        install::install(
            ctx,
            &install::Options {
                since,
                ..install::Options::default()
            },
            out,
        )?;
    }
    push(ctx, &plan.upstream, out)
}

/// Reads the changes, refuses secrets among them, fetches, and compares.
fn plan(ctx: &Ctx<'_>) -> Result<Plan, Error> {
    let git = ctx.git();
    let changes = git.changes();
    let files: Vec<RepoFile> = changes
        .iter()
        .filter(|c| c.kind != ChangeKind::Deleted)
        .map(|c| repo::file(&ctx.place.repo, c.path.clone()))
        .collect();
    let found = audit::screen(&files);
    if !found.is_empty() {
        return Err(Error::SyncRefused(found));
    }
    git.fetch().map_err(Error::FetchFailed)?;
    let upstream = format!("origin/{}", git.default_branch());
    let (incoming, outgoing) = if git.has_ref(&upstream) {
        (
            git.log(&format!("HEAD..{upstream}")),
            git.log(&format!("{upstream}..HEAD")),
        )
    } else {
        (Vec::new(), git.log("HEAD"))
    };
    Ok(Plan {
        changes,
        incoming,
        outgoing,
        upstream,
    })
}

/// Commits every change, with the message typed or the one suggested.
fn commit(ctx: &Ctx<'_>, list: &[Change], out: &mut Outcome) -> Result<(), Error> {
    let suggested = changes::commit_message(list);
    let typed = ctx.ext.prompt.ask(&present::message_question(&suggested));
    let message = if typed.is_empty() { suggested } else { typed };
    ctx.git()
        .commit_all(&message)
        .map_err(Error::CommitFailed)?;
    out.say(format!("Committed: {message}"));
    Ok(())
}

/// Pushes what this Mac has that `upstream` lacks.
fn push(ctx: &Ctx<'_>, upstream: &str, out: &mut Outcome) -> Result<(), Error> {
    let git = ctx.git();
    let ahead = if git.has_ref(upstream) {
        git.log(&format!("{upstream}..HEAD"))
    } else {
        git.log("HEAD")
    };
    if ahead.is_empty() {
        return Ok(());
    }
    git.push(&git.default_branch()).map_err(Error::PushFailed)?;
    out.append(present::pushed(ahead.len() as u64, upstream));
    Ok(())
}
