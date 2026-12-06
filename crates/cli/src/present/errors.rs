//! A command's refusal or failure, worded for the command line.

use crate::error::Error;
use dotfiles_core::manifest::FILE_NAME;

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
            "{what} changes this Mac, so it must run on the live checkout {},\n\
             but this repository is {} (a development copy). To set up the live checkout:\n  \
             {PROGRAM} init {}\n\
             A dry run, status, and check work here.",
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

/// The messages about the repository: Git, cloning, adding, syncing.
fn repository(error: &Error) -> String {
    match error {
        Error::NotARepo(p) => format!("{} is not a Git working tree", p.display()),
        Error::Dirty { repo, lines } => dirty(&repo.display().to_string(), lines),
        Error::FetchFailed(e) => format!("could not fetch from origin: {e}"),
        Error::NoUpstream(b) => format!("origin has no branch '{b}' to update from"),
        Error::MergeConflict { upstream, repo } => format!(
            "{upstream} conflicts with local commits in {}; resolve it there, then try again",
            repo.display()
        ),
        Error::LiveTaken { live, url } => {
            format!(
                "{} already exists and is not a clone of {url}; move it away first",
                live.display()
            )
        }
        Error::CloneFailed(e) => format!("clone failed: {e}"),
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
        Error::SyncRefused(found) => {
            let lines: Vec<String> = found.iter().map(super::check::line).collect();
            format!(
                "never commit these; nothing was committed or pushed: {}",
                lines.join("; ")
            )
        }
        Error::PushFailed(e) => format!("push failed: {e}"),
        Error::CommitFailed(e) => format!("commit failed: {e}"),
        Error::NotManaged(p) => format!(
            "{} is not linked by dotfiles.toml, and not in the repository",
            p.display()
        ),
        Error::DiffFailed(e) => format!("could not show the changes: {e}"),
        _ => format!("{error:?}"),
    }
}

fn dirty(repo: &str, lines: &[String]) -> String {
    let mut msg = vec![
        "the live checkout has uncommitted changes (usually edits an app made to a linked file):"
            .to_string(),
    ];
    msg.extend(lines.iter().map(|l| format!("  {l}")));
    msg.push(String::new());
    msg.push(format!("See them:  git -C {repo} diff"));
    msg.push("Keep them: commit and share them, and bring in the others' changes, with".into());
    msg.push(format!("  {PROGRAM} sync"));
    msg.push("Or discard them:".into());
    msg.push(format!("  git -C {repo} checkout -- . && {PROGRAM} update"));
    if lines.iter().any(|l| l.starts_with("??")) {
        msg.push(
            "Untracked files (??) are not covered by these commands: move or delete them first."
                .into(),
        );
    }
    msg.join("\n")
}
