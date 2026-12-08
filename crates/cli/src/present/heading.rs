//! The header each command opens with, so its output stands apart from the
//! shell prompts around it: `── Sync ──────`.

use super::style::section;
use crate::args::{Args, Command, WatchArg};

/// The command's name in its header, or `None` when it has none: `help` and
/// `version`, `status` (its view has its own), and the watcher's own check,
/// which only the launchd agent runs.
fn name(command: &Command) -> Option<&'static str> {
    Some(match command {
        Command::Help | Command::Version | Command::Status | Command::Watch(WatchArg::Run) => {
            return None;
        }
        Command::Init(_) => "Init",
        Command::Link(_) => "Link",
        Command::Unlink(_) => "Unlink",
        Command::Repair => "Repair",
        Command::Sync => "Sync",
        Command::Diff(_) => "Diff",
        Command::Discard(_) => "Discard",
        Command::Check => "Check",
        Command::Watch(_) => "Watcher",
    })
}

/// The header line for `args`, such as `── Link (dry run) ───`.
#[must_use]
pub fn heading(args: &Args) -> Option<String> {
    let name = name(&args.command)?;
    Some(if args.dry_run {
        section(&format!("{name} (dry run)"))
    } else {
        section(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::parse;
    use crate::present::style::plain;

    fn shown(line: &str) -> Option<String> {
        let argv: Vec<String> = line.split_whitespace().map(String::from).collect();
        heading(&parse(&argv).unwrap_or_else(|e| unreachable!("{e}"))).map(|h| plain(&h))
    }

    #[test]
    fn names_the_command_and_a_dry_run() {
        assert!(shown("sync").is_some_and(|h| h.starts_with("── Sync ──")));
        assert!(
            shown("link ~/.zshrc --dry-run").is_some_and(|h| h.starts_with("── Link (dry run) ──"))
        );
        assert!(shown("watch 3h").is_some_and(|h| h.starts_with("── Watcher ──")));
    }

    #[test]
    fn leaves_out_what_has_its_own_view_or_no_reader() {
        for line in ["status", "help", "version", "watch run"] {
            assert_eq!(shown(line), None, "{line}");
        }
    }
}
