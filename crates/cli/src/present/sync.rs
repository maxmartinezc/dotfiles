//! What `sync` will do, asks, and did.

use super::status::{change, count};
use crate::commands::SyncPlan;
use crate::outcome::Outcome;

/// The one question before anything happens.
pub const QUESTION: &str = "Go ahead? [y/N]";

/// The plan: what will be saved to the repository, and brought in from it.
#[must_use]
pub fn plan(p: &SyncPlan) -> Outcome {
    let mut out = Outcome::default();
    if !p.changes.is_empty() {
        out.say(format!(
            "To save to {} ({}):",
            p.remote,
            count(p.changes.len())
        ));
        out.stdout.extend(p.changes.iter().map(change));
    } else if p.recorded {
        out.say(format!(
            "To save to {}: what link or unlink recorded",
            p.remote
        ));
    }
    if !p.incoming.is_empty() {
        out.say(format!(
            "In {} but not on this Mac yet ({}), to bring in and install:",
            p.remote,
            count(p.incoming.len())
        ));
        out.stdout.extend(p.incoming.iter().map(change));
    }
    out
}

/// The question for a description of the change, with the suggestion.
#[must_use]
pub fn message_question(suggested: &str) -> String {
    format!("Describe the change [{suggested}]:")
}

/// Nothing to do.
#[must_use]
pub fn nothing(remote: &str) -> Outcome {
    Outcome::lines(vec![format!("Nothing to sync: {remote} is up to date.")])
}

/// The sync went through.
#[must_use]
pub fn done(remote: &str) -> Outcome {
    Outcome::lines(vec![format!("{remote} is up to date.")])
}
