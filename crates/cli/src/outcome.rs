//! What a command prints, and how it exits.
//!
//! A command writes into one [`Outcome`]. The one `main` makes is live: each
//! line prints at once, so lines such as "Installing missing Homebrew
//! packages" come before Homebrew's own output. Any other outcome (a
//! presenter's fragment, or one a test makes) keeps its lines.

use std::io::{self, Write};

use crate::present::style::Look;

/// The program name in messages.
pub const PROGRAM: &str = "dotfiles";

/// A command's output lines and exit code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Lines for standard output not printed yet.
    pub stdout: Vec<String>,
    /// Lines for standard error not printed yet.
    pub stderr: Vec<String>,
    /// The exit code.
    pub code: u8,
    live: bool,
    look: Look,
}

impl Outcome {
    /// An outcome that prints each line as it is added, finished by `look`.
    #[must_use]
    pub fn live(look: Look) -> Self {
        Self {
            live: true,
            look,
            ..Self::default()
        }
    }

    /// Success, printing `lines`.
    #[must_use]
    pub fn lines(lines: Vec<String>) -> Self {
        Self {
            stdout: lines,
            ..Self::default()
        }
    }

    /// A failure part way (exit 1).
    #[must_use]
    pub fn failure(message: &str) -> Self {
        Self {
            stderr: vec![format!("{PROGRAM} stopped: {message}")],
            code: 1,
            ..Self::default()
        }
    }

    /// A mistake, or a refusal before anything changed (exit 2).
    #[must_use]
    pub fn usage(message: &str) -> Self {
        Self {
            stderr: vec![format!("{PROGRAM}: error: {message}")],
            code: 2,
            ..Self::default()
        }
    }

    /// Adds a line to standard output.
    pub fn say(&mut self, line: impl Into<String>) {
        self.stdout.push(line.into());
        self.print();
    }

    /// Adds a line to standard error.
    pub fn warn(&mut self, line: impl Into<String>) {
        self.stderr.push(line.into());
        self.print();
    }

    /// Appends another outcome; the higher exit code wins.
    pub fn append(&mut self, other: Self) {
        self.stdout.extend(other.stdout);
        self.stderr.extend(other.stderr);
        self.code = self.code.max(other.code);
        self.print();
    }

    /// Prints everything not printed yet and returns the exit code.
    #[must_use]
    pub fn emit(mut self) -> u8 {
        self.live = true;
        self.print();
        self.code
    }

    fn print(&mut self) {
        if !self.live {
            return;
        }
        // A reader that went away (such as `| head`) is not an error worth
        // reporting: the lines are dropped instead of panicking.
        let mut stdout = io::stdout().lock();
        for line in self.stdout.drain(..) {
            let _ = writeln!(stdout, "{}", self.look.render(&line, false));
        }
        let _ = stdout.flush();
        let mut stderr = io::stderr().lock();
        for line in self.stderr.drain(..) {
            let _ = writeln!(stderr, "{}", self.look.render(&line, true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_lines_and_the_highest_code() {
        let mut out = Outcome::lines(vec!["a".into()]);
        out.append(Outcome::usage("bad"));
        out.append(Outcome::failure("broke"));
        assert_eq!(out.stdout, vec!["a"]);
        assert_eq!(
            out.stderr,
            vec!["dotfiles: error: bad", "dotfiles stopped: broke"]
        );
        assert_eq!(out.code, 2);
    }
}
