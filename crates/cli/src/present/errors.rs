//! A command's refusal or failure, worded for the command line.

use dotfiles_core::changes::{Change, repo_name};
use dotfiles_core::manifest::FILE_NAME;

use crate::error::Error;

use crate::outcome::{Outcome, PROGRAM};

/// The outcome for `error`: its message, and exit 2 for a refusal before any change.
#[must_use]
pub fn outcome(error: &Error) -> Outcome {
    let text = message(error);
    if error.is_usage() {
        Outcome::usage(&text)
    } else {
        Outcome::failure(&text)
    }
}

/// The message for `error`, without the program prefix.
#[must_use]
pub fn message(error: &Error) -> String {
    match error {
        Error::ManifestUnreadable { reason } => {
            format!("cannot read the manifest ({reason}); pass --repo DIR for another repository")
        }
        Error::Manifest(e) => format!("{FILE_NAME}: {e}"),
        Error::NotLiveCheckout {
            what,
            live,
            repo,
            url,
        } => format!(
            "{what} changes this Mac, so it must run in {}, the folder your files link to,\n\
             but this is {} (another copy). To set up {0}:\n  \
             {PROGRAM} init {}\n\
             A dry run, status, check, and diff work here.",
            live.display(),
            repo.display(),
            url.as_deref().unwrap_or("<repository url>"),
        ),
        Error::MissingSource(p) => format!("missing repository source: {}", p.display()),
        Error::BlockedParent(p) => format!("parent path is not a folder: {}", p.display()),
        Error::ToolsMissing(list) => format!("required tools missing: {}", list.join(" ")),
        Error::StepCommandMissing(c) => {
            format!("{c} is required for the setup steps; install it first (nothing was changed)")
        }
        Error::LinkFailed(r) => {
            format!("linking failed ({r}); changes made in this run were rolled back")
        }
        Error::Watcher(e) => format!("watcher setup failed: {e}"),
        other => repository(other),
    }
}

/// The messages about the repository: downloading, bringing in, saving.
fn repository(error: &Error) -> String {
    match error {
        Error::NotARepo(p) => format!(
            "{} is not a dotfiles repository (it has no Git history)",
            p.display()
        ),
        Error::Dirty { changes, remote } => dirty(changes, remote),
        Error::FetchFailed(e) => format!("could not reach the repository online: {e}"),
        Error::NoUpstream(remote) => {
            format!(
                "{remote} has nothing to bring in yet; save this Mac's files with {PROGRAM} sync"
            )
        }
        Error::MergeConflict {
            remote,
            repo,
            files,
        } => conflict(remote, &repo.display().to_string(), files),
        Error::LiveTaken { live, url } => {
            format!(
                "{} already exists and holds something other than {}; move it away first",
                live.display(),
                repo_name(Some(url))
            )
        }
        Error::CloneFailed(e) => format!("could not download the repository: {e}"),
        Error::SyncRefused(found) => {
            let lines: Vec<String> = found.iter().map(super::check::line).collect();
            format!(
                "these must never be saved to the repository, so nothing was changed: {}",
                lines.join("; ")
            )
        }
        Error::PushFailed(e) => format!("could not save to the repository online: {e}"),
        Error::CommitFailed(e) => format!("could not record the changes: {e}"),
        Error::NotManaged(p) => format!(
            "{} is not linked by dotfiles.toml, and not in the repository",
            p.display()
        ),
        Error::DiffFailed(e) => format!("could not show the changes: {e}"),
        Error::DiscardFailed(e) => format!("could not throw the changes away: {e}"),
        _ => linking(error),
    }
}

/// The messages of `link` and `unlink`.
fn linking(error: &Error) -> String {
    match error {
        Error::AdoptRefused { path, why } => {
            format!(
                "cannot link {}: {}",
                path.display(),
                super::adopt::refusal(why)
            )
        }
        Error::AdoptFailed(e) => format!("linking failed ({e}); everything was put back"),
        Error::ReleaseRefused { path, why } => {
            format!(
                "cannot unlink {}: {}",
                path.display(),
                super::release::refusal(why)
            )
        }
        Error::ReleaseFailed(e) => format!("unlinking failed ({e}); everything was put back"),
        _ => format!("{error:?}"),
    }
}

fn dirty(changes: &[Change], remote: &str) -> String {
    let mut msg = vec![format!(
        "this Mac has changes not saved to {remote} yet (often an app editing a linked file):"
    )];
    msg.extend(changes.iter().map(super::status::change));
    msg.push(String::new());
    msg.push(format!("See them:         {PROGRAM} diff"));
    msg.push(format!(
        "Keep them:        {PROGRAM} sync (it also brings in what is new)"
    ));
    msg.push(format!("Throw them away:  {PROGRAM} discard"));
    msg.join("\n")
}

fn conflict(remote: &str, repo: &str, files: &[String]) -> String {
    let what = if files.is_empty() {
        "some files".to_string()
    } else {
        files.join(", ")
    };
    format!(
        "{what} changed both on this Mac and in {remote}, in the same lines.\n\
         Nothing was lost: your changes are kept on this Mac, and {remote} was not touched.\n\
         To combine them by hand, with Git:\n  \
         cd {repo} && git pull\n  \
         (fix the lines Git marks in {what}, then: git commit -a)\n  \
         {PROGRAM} sync"
    )
}
