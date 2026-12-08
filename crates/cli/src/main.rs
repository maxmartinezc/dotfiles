//! The `dotfiles` command.
//!
//! `main` only wires things together: it parses the arguments, finds the
//! repository and home folder, picks the outside programs (launchd is left
//! alone on an alternate home), runs the command, and exits with its code.

mod args;
mod commands;
mod error;
mod external;
mod outcome;
mod present;
mod system;

use std::env;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dotfiles_core::adopt::normalise;
use dotfiles_core::manifest::FILE_NAME;
use dotfiles_core::place::Place;

use crate::args::{Args, Command};
use crate::commands::Ctx;
use crate::external::{
    BrewCli, External, Launchctl, Launchd, NpmCli, Osascript, PathTools, Sh, Terminal, Unmanaged,
};
use crate::outcome::{Outcome, PROGRAM};
use crate::present::style::Look;

const HELP: &str = include_str!("help.txt");

fn main() -> ExitCode {
    let argv: Vec<String> = env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut out = Outcome::live(look());
    dispatch(&argv, &mut out);
    ExitCode::from(out.emit())
}

fn dispatch(argv: &[String], out: &mut Outcome) {
    let args = match args::parse(argv) {
        Ok(a) => a,
        Err(e) => return out.append(Outcome::usage(&e)),
    };
    match &args.command {
        Command::Help => return out.say(HELP.trim_end()),
        Command::Version => return out.say(format!("{PROGRAM} {}", env!("CARGO_PKG_VERSION"))),
        _ => {}
    }
    let args = absolute_paths(args);
    let heading = present::heading::heading(&args);
    if let Some(h) = &heading {
        out.say("");
        out.say(h.clone());
    }
    match place(&args) {
        Ok(place) => with_ctx(place, |ctx| commands::run(&args, ctx, out)),
        Err(e) => out.append(Outcome::usage(&e)),
    }
    if heading.is_some() {
        out.say("");
    }
}

/// Builds the outside programs for `place` and runs `f` with them.
fn with_ctx(place: Place, f: impl FnOnce(&Ctx<'_>)) {
    let launchd: &dyn Launchd = if place.sets_up_mac() {
        &Launchctl::default()
    } else {
        &Unmanaged
    };
    let scripts = Sh::new(&place.repo);
    let ctx = Ctx {
        ext: External {
            tools: &PathTools,
            homebrew: &BrewCli,
            npm: &NpmCli,
            scripts: &scripts,
            launchd,
            notifier: &Osascript,
            prompt: &Terminal,
        },
        program: program(),
        stamp: backup_stamp(),
        repo_git: std::cell::OnceCell::new(),
        place,
    };
    f(&ctx);
}

/// How lines print: colors only on a terminal, unless `NO_COLOR` is set or
/// `TERM` is `dumb`; paths under the real home folder as `~`.
fn look() -> Look {
    let wanted = env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && env::var_os("TERM").is_none_or(|t| t != "dumb");
    Look {
        color_out: wanted && io::stdout().is_terminal(),
        color_err: wanted && io::stderr().is_terminal(),
        home: env::var_os("HOME")
            .map(PathBuf::from)
            .and_then(|h| h.canonicalize().ok())
            .map(|h| h.to_string_lossy().into_owned()),
    }
}

/// The folders to work on: the home from `--home` or `$HOME`; the repository
/// from `--repo`, `$DOTFILES_REPO`, the nearest folder up with a manifest, or
/// the live checkout. `init` always works on the live checkout.
fn place(args: &Args) -> Result<Place, String> {
    let (home, real_home) = match &args.home {
        Some(h) => (expand(h), false),
        None => (
            env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("HOME is not set")?,
            true,
        ),
    };
    let home = home
        .canonicalize()
        .map_err(|_| format!("home does not exist: {}", home.display()))?;
    let live = home.join(Place::LIVE_DIR);
    if matches!(args.command, Command::Init(_)) {
        let place = Place {
            repo: live,
            home,
            real_home,
            live_checkout: true,
        };
        return Ok(place);
    }
    let repo = repo(args, &live)?;
    let live_checkout = live.canonicalize().is_ok_and(|l| l == repo);
    Ok(Place {
        repo,
        home,
        real_home,
        live_checkout,
    })
}

fn repo(args: &Args, live: &Path) -> Result<PathBuf, String> {
    let chosen = args
        .repo
        .as_deref()
        .map(expand)
        .or_else(|| env::var_os("DOTFILES_REPO").map(|r| expand(Path::new(&r))))
        .or_else(|| {
            let cwd = env::current_dir().ok()?;
            cwd.ancestors()
                .find(|d| d.join(FILE_NAME).is_file())
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| live.to_path_buf());
    chosen.canonicalize().map_err(|_| {
        format!(
            "no dotfiles repository at {}; clone one with `{PROGRAM} init URL`, or pass --repo DIR",
            chosen.display()
        )
    })
}

/// Makes `link`, `unlink`, `diff` and `discard` paths absolute: `~` expanded, relative to the current
/// folder, and the parent folder resolved (not the path itself, which may be
/// a link that `link` and `unlink` must see).
fn absolute_paths(mut args: Args) -> Args {
    if let Command::Link(paths)
    | Command::Unlink(paths)
    | Command::Diff(paths)
    | Command::Discard(paths) = &mut args.command
    {
        let cwd = env::current_dir().unwrap_or_default();
        for p in paths.iter_mut() {
            let full = normalise(&cwd.join(expand(p)));
            let parent = full.parent().and_then(|d| d.canonicalize().ok());
            *p = match (parent, full.file_name()) {
                (Some(dir), Some(name)) => dir.join(name),
                _ => full,
            };
        }
    }
    args
}

fn expand(p: &Path) -> PathBuf {
    match (p.strip_prefix("~"), env::var_os("HOME")) {
        (Ok(rest), Some(h)) => PathBuf::from(h).join(rest),
        _ => p.to_path_buf(),
    }
}

/// This program's path, for the watcher agent.
fn program() -> String {
    env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .map_or_else(|| PROGRAM.to_string(), |p| p.to_string_lossy().into_owned())
}

/// The backup folder name: local time and process id.
fn backup_stamp() -> String {
    let now = jiff::ZonedDateTime::now();
    format!("{}-{}", now.strftime("%Y%m%d-%H%M%S"), std::process::id())
}
