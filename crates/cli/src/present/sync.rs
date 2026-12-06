//! What `sync` found, asked, and pushed.

use super::status::commits;
use crate::outcome::Outcome;

/// The commits to push (newest first), or that there are none.
#[must_use]
pub fn pending(list: &[String], dirty: usize) -> Outcome {
    let mut out = Outcome::default();
    if list.is_empty() {
        out.say("Nothing to push.");
    } else {
        out.say(format!("{} only on this Mac:", commits(list.len() as u64)));
        out.stdout.extend(list.iter().map(|c| format!("  {c}")));
    }
    if dirty > 0 {
        out.say(format!(
            "{dirty} uncommitted change(s) are not included; commit them first to share them."
        ));
    }
    out
}

/// The question before pushing.
#[must_use]
pub fn question(n: u64, upstream: &str) -> String {
    format!("Push {} to {upstream}? [y/N]", commits(n))
}

/// The push went through.
#[must_use]
pub fn pushed(n: u64, upstream: &str) -> Outcome {
    Outcome::lines(vec![format!("Pushed {} to {upstream}.", commits(n))])
}
