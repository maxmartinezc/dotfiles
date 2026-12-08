//! What `diff` and `discard` say.

use dotfiles_core::changes::Change;

use super::status::change;
use super::words::count;
use crate::outcome::Outcome;

/// The one question before `discard` throws anything away.
pub const DISCARD_QUESTION: &str = "Throw them away? [y/N]";

/// `diff` found nothing.
#[must_use]
pub fn none(remote: &str) -> Outcome {
    Outcome::lines(vec![format!(
        "No changes: everything here is saved to {remote}."
    )])
}

/// The new files `diff` cannot show as differences.
#[must_use]
pub fn new_files(new: &[Change]) -> Outcome {
    if new.is_empty() {
        return Outcome::default();
    }
    let mut out = Outcome::lines(vec!["New files, not shown above:".into()]);
    out.stdout
        .extend(new.iter().map(|c| format!("  {}", c.path)));
    out
}

/// What `discard` would throw away.
#[must_use]
pub fn to_discard(edits: &[Change]) -> Outcome {
    let mut out = Outcome::lines(vec![format!("To throw away ({}):", count(edits.len()))]);
    out.stdout.extend(edits.iter().map(change));
    out
}

/// What `discard` threw away.
#[must_use]
pub fn discarded(n: usize) -> Outcome {
    Outcome::lines(vec![format!("Threw away {}.", count(n))])
}
