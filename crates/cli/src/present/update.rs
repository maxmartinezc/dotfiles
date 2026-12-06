//! What `update` brought in, and what `init` downloaded.

use std::path::Path;

use crate::commands::{LiveCheckout, Pull, Pulled};

use dotfiles_core::changes::repo_name;
use dotfiles_core::manifest::FILE_NAME;

use super::status::count;

use crate::outcome::{Outcome, PROGRAM};

/// What `update` (or `sync`) brought in.
#[must_use]
pub fn pulled(p: &Pulled) -> Outcome {
    let remote = &p.remote;
    Outcome::lines(vec![match p.pull {
        Pull::UpToDate => format!("Nothing new in {remote}."),
        Pull::FastForwarded | Pull::Merged => {
            format!("Brought in {} from {remote}.", count(p.changes))
        }
    }])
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
