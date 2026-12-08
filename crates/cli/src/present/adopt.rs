//! What `link` did or would do.

use dotfiles_core::adopt::{Adoption, Refusal};

use super::check::line;
use crate::commands::{Inner, Kept, Preview};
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
        let files = match p.files.len() {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        };
        out.say(format!("{head} ({files}{ignored}):"));
        out.stdout.extend(p.files.iter().map(|f| format!("  {f}")));
        out.stdout.extend(
            p.absorbs
                .iter()
                .map(|(l, inner)| taken_in(&l.target, *inner)),
        );
    }
    out
}

/// What linking the folder does to an entry inside it.
fn taken_in(target: &str, inner: Inner) -> String {
    let what = match inner {
        Inner::Linked | Inner::Missing => "its own entry goes; the folder's link covers it",
        Inner::Replaced { differs: false } => {
            "it was replaced by a regular file, the same as the repository's copy"
        }
        Inner::Replaced { differs: true } => {
            "it was replaced by a regular file that differs: yours is kept, the repository's \
             older copy goes to the backup"
        }
    };
    format!("Takes in ~/{target}: {what}")
}

/// What was linked, and the files kept over an older repository copy.
#[must_use]
pub fn added(planned: &[Adoption], kept: &[Kept]) -> Outcome {
    let mut out = Outcome::default();
    for a in planned {
        out.say(format!("Linked {} as {}", home(a), a.source));
        for l in &a.absorbs {
            out.say(format!(
                "  it takes in ~/{}, which no longer needs its own entry",
                l.target
            ));
        }
    }
    for k in kept {
        out.say(format!(
            "Kept your ~/{}; the repository's older copy is in {}",
            k.target,
            k.saved.display()
        ));
    }
    out
}

/// The reminder to save what `link` or `unlink` recorded.
#[must_use]
pub fn to_save(remote: &str) -> Outcome {
    Outcome::lines(vec![format!(
        "Run {PROGRAM} sync to save this to {remote}."
    )])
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
        Refusal::KeptElsewhere(l) => format!(
            "dotfiles.toml links ~/{} inside it from {} in the repository; unlink that first",
            l.target, l.source
        ),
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
