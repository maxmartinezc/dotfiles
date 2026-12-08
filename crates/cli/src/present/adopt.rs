//! What `link` did or would do.

use dotfiles_core::adopt::{Adoption, Refusal};
use dotfiles_core::paths::below;
use dotfiles_core::status::{LinkState, Replaced};

use super::check::line;
use super::words::plural;
use crate::commands::{Kept, Preview};
use crate::outcome::{Outcome, PROGRAM};

/// `~/` and the path under home.
fn home(a: &Adoption) -> String {
    format!("~/{}", a.target)
}

/// Where it goes in the repository, when not at the same path.
fn place(a: &Adoption) -> String {
    if a.source == a.target {
        String::new()
    } else {
        format!(" as {}", a.source)
    }
}

/// `1 file`, `2 files`, and the ones `.gitignore` leaves out.
fn files(p: &Preview) -> String {
    let n = plural(p.files.len(), "file");
    match p.ignored {
        0 => n,
        i => format!("{n}; {i} ignored by .gitignore"),
    }
}

/// The path of a taken-in entry inside the folder.
fn inside<'a>(a: &Adoption, target: &'a str) -> &'a str {
    below(&a.target, target).unwrap_or(target)
}

/// What linking the folder will do with an entry already linked inside it.
fn note(inner: LinkState) -> &'static str {
    match inner {
        LinkState::Linked => "already linked on its own; the folder's link will cover it",
        LinkState::NotLinked => {
            "not in your home folder; the repository's copy goes into the folder"
        }
        LinkState::Replaced(Replaced::Same) => {
            "already in the repository; the folder's link will cover it"
        }
        LinkState::Replaced(Replaced::Differs) => {
            "changed by an app: your version is kept, the repository's older one goes to the \
             backup"
        }
    }
}

/// The dry run: each path, and for a folder the files it will save, with a
/// note on those already linked on their own.
#[must_use]
pub fn would_link(previews: &[Preview]) -> Outcome {
    let mut out = Outcome::default();
    for p in previews {
        let a = &p.adoption;
        let head = format!(
            "Would move {} into the repository{} and link it",
            home(a),
            place(a)
        );
        if !p.is_folder {
            out.say(format!("{head}."));
            continue;
        }
        out.say(format!("{head} ({}):", files(p)));
        let notes: Vec<(&str, LinkState)> = p
            .absorbs
            .iter()
            .map(|(l, inner)| (inside(a, &l.target), *inner))
            .collect();
        let width = p.files.iter().map(String::len).max().unwrap_or(0);
        for f in &p.files {
            match notes.iter().find(|(rel, _)| rel == f) {
                Some((_, inner)) => out.say(format!("  {f:<width$}  {}", note(*inner))),
                None => out.say(format!("  {f}")),
            }
        }
        // Entries with nothing in the home folder are not among its files.
        for (rel, inner) in notes
            .iter()
            .filter(|(rel, _)| !p.files.iter().any(|f| f == rel))
        {
            out.say(format!("  {rel:<width$}  {}", note(*inner)));
        }
    }
    out.say("Nothing was changed.");
    out
}

/// What was linked, the entries its folder now covers, and the files kept
/// over an older repository copy.
#[must_use]
pub fn added(previews: &[Preview], kept: &[Kept]) -> Outcome {
    let mut out = Outcome::default();
    for p in previews {
        let a = &p.adoption;
        let count = if p.is_folder {
            format!(" ({})", files(p))
        } else {
            String::new()
        };
        out.say(format!(
            "Moved {} into the repository{} and linked it{count}.",
            home(a),
            place(a)
        ));
        for (l, _) in &p.absorbs {
            let rel = inside(a, &l.target);
            match kept.iter().find(|k| k.target == l.target) {
                Some(k) => out.say(format!(
                    "  Kept your {rel} (changed by an app); the repository's older one is in {}",
                    k.saved.display()
                )),
                None => out.say(format!("  {rel} is now covered by the folder's link.")),
            }
        }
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
