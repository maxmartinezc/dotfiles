//! `dotfiles sync`: save this Mac's changes to the repository online and bring
//! in (and install) what is new there, in one go after one confirmation.

use dotfiles_core::audit::{self, RepoFile};
use dotfiles_core::changes::{self, Change, ChangeKind};

use super::{Ctx, install, require_live, update};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::{sync as present, update as present_update};
use crate::system::repo;

/// What a sync would do.
pub struct Plan {
    /// The files that differ from what the repository online has.
    pub changes: Vec<Change>,
    /// Whether `link` or `unlink` recorded something not saved online yet.
    pub recorded: bool,
    /// The files the repository online changed that this Mac lacks.
    pub incoming: Vec<Change>,
    /// The repository's name.
    pub remote: String,
}

/// Shows the plan, asks once, then saves and brings in.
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
    if plan.changes.is_empty() && plan.incoming.is_empty() && !plan.recorded {
        out.append(present::nothing(&plan.remote));
        return Ok(());
    }
    out.append(present::plan(&plan));
    if !ctx.ext.prompt.confirm(present::QUESTION) {
        out.say("Nothing was changed.");
        return Ok(());
    }
    let edits = ctx.git().changes();
    if !edits.is_empty() {
        record(ctx, &edits)?;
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
    push(ctx)?;
    out.append(present::done(&plan.remote));
    Ok(())
}

/// Fetches, reads both sides, and refuses secrets among this Mac's files.
fn plan(ctx: &Ctx<'_>) -> Result<Plan, Error> {
    let git = ctx.git();
    git.fetch().map_err(Error::FetchFailed)?;
    let changes = git.unsaved();
    let files: Vec<RepoFile> = changes
        .iter()
        .filter(|c| c.kind != ChangeKind::Deleted)
        .map(|c| repo::file(&ctx.place.repo, c.path.clone()))
        .collect();
    let found = audit::screen(&files);
    if !found.is_empty() {
        return Err(Error::SyncRefused(found));
    }
    Ok(Plan {
        changes,
        recorded: !ahead(ctx).is_empty(),
        incoming: git.incoming(),
        remote: ctx.remote(),
    })
}

/// Records every edit, described as typed or as suggested.
fn record(ctx: &Ctx<'_>, edits: &[Change]) -> Result<(), Error> {
    let suggested = changes::commit_message(edits);
    let typed = ctx.ext.prompt.ask(&present::message_question(&suggested));
    let message = if typed.is_empty() { suggested } else { typed };
    ctx.git().commit_all(&message).map_err(Error::CommitFailed)
}

/// What this Mac recorded that the repository online lacks.
fn ahead(ctx: &Ctx<'_>) -> Vec<String> {
    let git = ctx.git();
    let upstream = git.upstream();
    if git.has_ref(&upstream) {
        git.log(&format!("{upstream}..HEAD"))
    } else {
        git.log("HEAD")
    }
}

/// Sends what this Mac recorded to the repository online.
fn push(ctx: &Ctx<'_>) -> Result<(), Error> {
    if ahead(ctx).is_empty() {
        return Ok(());
    }
    let git = ctx.git();
    git.push(&git.default_branch()).map_err(Error::PushFailed)
}
