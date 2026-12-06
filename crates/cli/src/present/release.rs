//! What `unlink` did or would do.

use dotfiles_core::manifest::Link;
use dotfiles_core::release::{ReleaseRefusal, commit_message};

use crate::outcome::{Outcome, PROGRAM};

/// One line per entry: `{verb} ~/target (back from source)`.
fn lines(verb: &str, planned: &[Link]) -> Vec<String> {
    planned
        .iter()
        .map(|l| format!("{verb} ~/{} (back from {})", l.target, l.source))
        .collect()
}

/// The dry run.
#[must_use]
pub fn would_unlink(planned: &[Link]) -> Outcome {
    Outcome::lines(lines("Would unlink", planned))
}

/// What was unlinked and committed.
#[must_use]
pub fn unlinked(planned: &[Link]) -> Outcome {
    let mut out = Outcome::lines(lines("Unlinked", planned));
    out.say(format!("Committed: {}", commit_message(planned)));
    out
}

/// Why a path cannot be unlinked.
#[must_use]
pub fn refusal(why: &ReleaseRefusal) -> String {
    match why {
        ReleaseRefusal::OutsideHome => "it is not inside your home folder".into(),
        ReleaseRefusal::NotLinked => "dotfiles.toml has no [[link]] for it".into(),
        ReleaseRefusal::NotItsLink(source) => format!(
            "it is not the link to {source} (anymore); run {PROGRAM} install, or remove the entry by hand"
        ),
        ReleaseRefusal::UsedBy(user) => {
            format!("{user} in dotfiles.toml still uses it; change that first")
        }
    }
}
