//! Asking on the terminal.

use std::io::{self, BufRead, IsTerminal, Write};

use super::Prompt;

/// Asks on standard output and reads the answer from standard input.
#[derive(Debug, Default)]
pub struct Terminal;

impl Prompt for Terminal {
    fn confirm(&self, question: &str) -> bool {
        let answer = self.ask(question).to_lowercase();
        matches!(answer.as_str(), "y" | "yes")
    }

    fn ask(&self, question: &str) -> String {
        let _ = write!(io::stdout(), "{question} ");
        let _ = io::stdout().flush();
        let mut answer = String::new();
        let _ = io::stdin().lock().read_line(&mut answer);
        if !io::stdin().is_terminal() {
            // The answer was not typed, so nothing ended the question's line.
            let _ = writeln!(io::stdout());
        }
        answer.trim().to_string()
    }
}
