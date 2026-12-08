//! Command-line arguments.

use std::path::PathBuf;

use dotfiles_core::interval::Interval;

/// A watcher request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchArg {
    /// Show the watcher state.
    Status,
    /// Turn it on.
    On,
    /// Turn it off.
    Off,
    /// Set how often it checks.
    Every(Interval),
    /// Run one check (what the launchd agent runs).
    Run,
}

/// The command to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Show help.
    Help,
    /// Show the version.
    Version,
    /// Clone a repository as the live checkout and set this Mac up from it.
    Init(String),
    /// Move files from home into the repository, link them back, and commit.
    Link(Vec<PathBuf>),
    /// Put linked files back in home, drop their entries, and commit.
    Unlink(Vec<PathBuf>),
    /// Make this Mac match the repository: link, set up, watcher.
    Repair,
    /// Save this Mac's changes to the repository and bring in what is new.
    Sync,
    /// Show the state of this Mac.
    Status,
    /// Show what is not saved to the repository yet, all or for some paths.
    Diff(Vec<PathBuf>),
    /// Throw away edits not saved yet, all or for some paths, after asking.
    Discard(Vec<PathBuf>),
    /// Audit the repository.
    Check,
    /// Manage the watcher.
    Watch(WatchArg),
}

/// Parsed arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// The command.
    pub command: Command,
    /// `--dry-run`.
    pub dry_run: bool,
    /// `--no-watcher`.
    pub no_watcher: bool,
    /// `--links` (status): list every link.
    pub links: bool,
    /// `--home DIR`.
    pub home: Option<PathBuf>,
    /// `--repo DIR`.
    pub repo: Option<PathBuf>,
    /// `--as PATH` (add): where the file goes in the repository.
    pub as_path: Option<String>,
}

fn applies(cmd: &Command, flag: &str) -> bool {
    use Command as C;
    match flag {
        "--dry-run" => matches!(
            cmd,
            C::Repair | C::Init(_) | C::Watch(_) | C::Link(_) | C::Unlink(_)
        ),
        "--as" => matches!(cmd, C::Link(_)),
        "--no-watcher" => matches!(cmd, C::Repair | C::Init(_)),
        "--links" => matches!(cmd, C::Status),
        "--home" => matches!(
            cmd,
            C::Repair
                | C::Init(_)
                | C::Status
                | C::Watch(_)
                | C::Link(_)
                | C::Unlink(_)
                | C::Sync
                | C::Diff(_)
                | C::Discard(_)
        ),
        "--repo" => !matches!(cmd, C::Help | C::Version | C::Init(_)),
        _ => false,
    }
}

type Words<'a> = std::iter::Peekable<std::slice::Iter<'a, &'a str>>;

/// Parses the arguments after the program name.
///
/// # Errors
/// A usage message.
pub fn parse(argv: &[String]) -> Result<Args, String> {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut it = words.iter().peekable();
    let command = command(&mut it)?;
    let mut args = Args {
        command,
        dry_run: false,
        no_watcher: false,
        links: false,
        home: None,
        repo: None,
        as_path: None,
    };
    while let Some(a) = it.next() {
        if matches!(*a, "-h" | "--help") {
            args.command = Command::Help;
            return Ok(args);
        }
        option(&mut args, a, &mut it)?;
    }
    Ok(args)
}

fn command(it: &mut Words<'_>) -> Result<Command, String> {
    Ok(match it.next().copied() {
        None | Some("help" | "-h" | "--help") => Command::Help,
        Some("version" | "-V" | "--version") => Command::Version,
        Some("repair") => Command::Repair,
        Some("status") => Command::Status,
        Some("check") => Command::Check,
        Some("sync") => Command::Sync,
        Some(word @ ("diff" | "discard")) => {
            let mut paths = Vec::new();
            while let Some(p) = it.next_if(|w| !w.starts_with('-')) {
                paths.push(PathBuf::from(p));
            }
            if word == "diff" {
                Command::Diff(paths)
            } else {
                Command::Discard(paths)
            }
        }
        Some(word @ ("link" | "unlink")) => {
            let mut paths = Vec::new();
            while let Some(p) = it.next_if(|w| !w.starts_with('-')) {
                paths.push(PathBuf::from(p));
            }
            if paths.is_empty() {
                return Err(format!(
                    "{word} needs a file or folder, for example: dotfiles {word} ~/.zshrc"
                ));
            }
            if word == "link" {
                Command::Link(paths)
            } else {
                Command::Unlink(paths)
            }
        }
        Some("init") => match it.next() {
            Some(url) if !url.starts_with('-') => Command::Init((*url).to_string()),
            _ => {
                return Err("init needs a repository URL, for example: dotfiles init https://github.com/you/my-dotfiles".into());
            }
        },
        Some("watch") => Command::Watch(watch_arg(it)?),
        Some(flag) if flag.starts_with('-') => {
            return Err(format!(
                "choose a command first, for example: dotfiles repair {flag} (see: dotfiles help)"
            ));
        }
        Some("install") => return Err("install is now called repair: dotfiles repair".into()),
        Some("update") => return Err("update is gone: dotfiles sync brings in what is new".into()),
        Some(other) => return Err(format!("unknown command: {other} (see: dotfiles help)")),
    })
}

fn watch_arg(it: &mut Words<'_>) -> Result<WatchArg, String> {
    let Some(value) = it.next_if(|v| !v.starts_with('-')) else {
        return Ok(WatchArg::Status);
    };
    Ok(match *value {
        "status" => WatchArg::Status,
        "on" => WatchArg::On,
        "off" => WatchArg::Off,
        "run" => WatchArg::Run,
        other => WatchArg::Every(Interval::parse(other).ok_or_else(|| {
            format!(
                "watch: expected on, off, status, or one of: {} (got '{other}')",
                Interval::choices()
            )
        })?),
    })
}

fn option(args: &mut Args, a: &str, it: &mut Words<'_>) -> Result<(), String> {
    if !a.starts_with('-') {
        return Err(format!("unexpected argument: {a}"));
    }
    if !matches!(
        a,
        "--dry-run" | "--no-watcher" | "--links" | "--home" | "--repo" | "--as"
    ) {
        return Err(format!("unknown option: {a} (see: dotfiles help)"));
    }
    if !applies(&args.command, a) {
        return Err(format!(
            "{a} does not apply to this command (see: dotfiles help)"
        ));
    }
    match a {
        "--dry-run" => args.dry_run = true,
        "--no-watcher" => args.no_watcher = true,
        "--links" => args.links = true,
        "--as" => {
            let v = it.next().ok_or("--as needs a path in the repository")?;
            args.as_path = Some((*v).to_string());
        }
        _ => {
            let v = it.next().ok_or_else(|| format!("{a} needs a directory"))?;
            let path = Some(PathBuf::from(v));
            if a == "--home" {
                args.home = path;
            } else {
                args.repo = path;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
