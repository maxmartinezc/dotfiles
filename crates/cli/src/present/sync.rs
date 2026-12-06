//! What `sync` will do, asks, and did.

use super::status::{change, commits};
use crate::commands::SyncPlan;
use crate::outcome::Outcome;

/// The one question before anything happens.
pub const QUESTION: &str = "Go ahead? [y/N]";

/// The plan: what will be committed, brought in, and pushed.
#[must_use]
pub fn plan(p: &SyncPlan) -> Outcome {
    let mut out = Outcome::default();
    if !p.changes.is_empty() {
        let n = p.changes.len();
        let noun = if n == 1 { "change" } else { "changes" };
        out.say(format!("To commit ({n} {noun}):"));
        out.stdout.extend(p.changes.iter().map(change));
    }
    if !p.incoming.is_empty() {
        out.say(format!(
            "To bring in from {} ({}), then install:",
            p.upstream,
            commits(p.incoming.len() as u64)
        ));
        out.stdout
            .extend(p.incoming.iter().map(|c| format!("  {c}")));
    }
    if !p.outgoing.is_empty() || !p.changes.is_empty() {
        out.say(format!("To push to {}:", p.upstream));
        if !p.changes.is_empty() {
            out.say("  the commit of the changes above");
        }
        out.stdout
            .extend(p.outgoing.iter().map(|c| format!("  {c}")));
    }
    out
}

/// The commit message question, with the suggestion.
#[must_use]
pub fn message_question(suggested: &str) -> String {
    format!("Commit message [{suggested}]:")
}

/// The push went through.
#[must_use]
pub fn pushed(n: u64, upstream: &str) -> Outcome {
    Outcome::lines(vec![format!("Pushed {} to {upstream}.", commits(n))])
}
