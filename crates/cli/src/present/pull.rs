//! What `sync` brought in, and what `init` downloaded.

use std::path::Path;

use crate::commands::LiveCheckout;

use dotfiles_core::changes::repo_name;
use dotfiles_core::manifest::FILE_NAME;

use super::status::count;

use crate::outcome::{Outcome, PROGRAM};

/// What `sync` brought in: `changes` files from `remote`.
#[must_use]
pub fn pulled(changes: usize, remote: &str) -> Outcome {
    Outcome::lines(vec![format!(
        "Brought in {} from {remote}.",
        count(changes)
    )])
}

/// What `init` did with `~/.dotfiles`.
#[must_use]
pub fn cloned(c: LiveCheckout, url: &str, live: &Path) -> Outcome {
    let live = live.display();
    let name = repo_name(Some(url));
    Outcome::lines(vec![match c {
        LiveCheckout::AlreadyThere => format!("{live} already holds {name}"),
        LiveCheckout::WouldClone => format!("Would download {name} into {live}"),
        LiveCheckout::Cloned => format!("Downloaded {name} into {live}"),
    }])
}

/// `init` wrote a starter manifest.
#[must_use]
pub fn started() -> Outcome {
    Outcome::lines(vec![format!(
        "The repository had no {FILE_NAME}, so a starter one was added.\n\
         Add files from your home folder with: {PROGRAM} link ~/.zshrc"
    )])
}
