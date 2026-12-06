//! What `link` did or would do.

use dotfiles_core::adopt::{Adoption, Refusal, commit_message};
use dotfiles_core::watcher::Unpushed;

use super::check::line;
use super::status::commits;
use crate::commands::Preview;
use crate::outcome::{Outcome, PROGRAM};

/// `~/` and the path under home.
fn home(a: &Adoption) -> String {
    format!("~/{}", a.target)
}

/// The dry run: each path, and for a folder the files it will commit.
#[must_use]
pub fn would_link(previews: &[Preview]) -> Outcome {
    let mut out = Outcome::default();
    for p in previews {
        let head = format!("Would link {} as {}", home(&p.adoption), p.adoption.source);
        if !p.is_folder {
            out.say(head);
            continue;
        }
        let ignored = match p.ignored {
            0 => String::new(),
            n => format!("; {n} ignored by .gitignore"),
        };
        out.say(format!("{head} ({} files{ignored}):", p.files.len()));
        out.stdout.extend(p.files.iter().map(|f| format!("  {f}")));
    }
    out
}

/// What was linked and committed.
#[must_use]
pub fn added(planned: &[Adoption]) -> Outcome {
    let mut out = Outcome::lines(
        planned
            .iter()
            .map(|a| format!("Linked {} as {}", home(a), a.source))
            .collect(),
    );
    out.say(format!("Committed: {}", commit_message(planned)));
    out
}

/// What is waiting to be pushed.
#[must_use]
pub fn to_push(unpushed: Unpushed) -> Outcome {
    let n = match unpushed {
        Unpushed::Commits(0) => return Outcome::default(),
        Unpushed::Commits(n) => commits(n),
        Unpushed::NotPushed => "Commits".into(),
    };
    Outcome::lines(vec![format!("{n} to push; run: {PROGRAM} sync")])
}

/// Why a path cannot be linked.
#[must_use]
pub fn refusal(why: &Refusal) -> String {
    match why {
        Refusal::OutsideHome => "it is not inside your home folder".into(),
        Refusal::InsideCheckout => "it is inside the dotfiles repository".into(),
        Refusal::Missing => "it does not exist".into(),
        Refusal::IsLink => {
            "it is a link; add the file it points to, or replace the link with the file first"
                .into()
        }
        Refusal::HasGitRepository => "it holds a Git repository of its own".into(),
        Refusal::AlreadyLinked => "it is already linked by dotfiles.toml".into(),
        Refusal::SourceTaken(s) => {
            format!("the repository already has {s}; choose another place with --as")
        }
        Refusal::BadPath(e) => e.to_string(),
        Refusal::AllIgnored => {
            "everything in it is ignored by .gitignore, so nothing would be committed".into()
        }
        Refusal::AsWithSeveral => "--as works with one path at a time".into(),
        Refusal::Unsafe(found) => {
            let lines: Vec<String> = found.iter().map(line).collect();
            format!("never track it: {}", lines.join("; "))
        }
    }
}
