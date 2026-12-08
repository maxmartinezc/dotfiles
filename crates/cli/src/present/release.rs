//! What `unlink` did or would do.

use dotfiles_core::manifest::{FILE_NAME, Link};
use dotfiles_core::release::{EditError, ReleaseRefusal, User};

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

/// What was unlinked.
#[must_use]
pub fn unlinked(planned: &[Link]) -> Outcome {
    Outcome::lines(lines("Unlinked", planned))
}

/// Why a path cannot be unlinked.
#[must_use]
pub fn refusal(why: &ReleaseRefusal) -> String {
    match why {
        ReleaseRefusal::OutsideHome => "it is not inside your home folder".into(),
        ReleaseRefusal::NotLinked => "dotfiles.toml has no [[link]] for it".into(),
        ReleaseRefusal::NotItsLink(source) => format!(
            "it is not the link to {source} (anymore); run {PROGRAM} repair, or remove the entry by hand"
        ),
        ReleaseRefusal::UsedBy(user) => {
            let user = match user {
                User::Step(name) => format!("the step '{name}'"),
                User::CheckRules => "the [check] rules".to_string(),
                User::Limit => "a [[check.limit]]".to_string(),
            };
            format!("{user} in dotfiles.toml still uses it; change that first")
        }
    }
}

/// Why `dotfiles.toml` could not be edited, as a failure message.
#[must_use]
pub fn edit_failed(e: &EditError) -> String {
    match e {
        EditError::NotFound(target) => {
            format!("no [[link]] entry for {target} was found in {FILE_NAME}")
        }
        EditError::Unsafe => {
            format!("{FILE_NAME} could not be edited safely; remove the entries by hand")
        }
    }
}
