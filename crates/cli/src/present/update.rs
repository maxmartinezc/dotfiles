//! The pull line of `update`, and `init`'s clone line.

use std::path::Path;

use crate::commands::{LiveCheckout, Pull, Pulled};

use dotfiles_core::manifest::FILE_NAME;

use crate::outcome::{Outcome, PROGRAM};

/// How the pull went.
#[must_use]
pub fn pulled(p: &Pulled) -> Outcome {
    let up = &p.upstream;
    Outcome::lines(vec![match p.pull {
        Pull::UpToDate => format!("Already up to date with {up}."),
        Pull::FastForwarded => format!("Fast-forwarded to {up}."),
        Pull::Merged => format!("Merged {up} into the current branch."),
    }])
}

/// What `init` did with `~/.dotfiles`.
#[must_use]
pub fn cloned(c: LiveCheckout, url: &str, live: &Path) -> Outcome {
    let live = live.display();
    Outcome::lines(vec![match c {
        LiveCheckout::AlreadyThere => format!("{live} is already a clone of {url}"),
        LiveCheckout::WouldClone => format!("Would clone {url} into {live}"),
        LiveCheckout::Cloned => format!("Cloned {url} into {live}"),
    }])
}

/// `init` wrote a starter manifest.
#[must_use]
pub fn started() -> Outcome {
    Outcome::lines(vec![format!(
        "The repository had no {FILE_NAME}, so a starter one was written and committed.\n\
         Add files from your home folder with: {PROGRAM} link ~/.zshrc"
    )])
}
