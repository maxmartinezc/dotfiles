//! Counting words shared by the presenters.

/// `1 change`, `2 changes`.
#[must_use]
pub fn count(n: usize) -> String {
    plural(n, "change")
}

/// `1 file`, `2 files`: `n` of `noun`, which takes an `s` for more than one.
#[must_use]
pub fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
