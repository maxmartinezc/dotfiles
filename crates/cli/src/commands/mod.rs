//! The commands. Each reads what it needs, asks the core what to do, and does
//! it: straight-line code that decides nothing itself.

mod absorb;
mod adopt;
mod check;
mod diff;
mod discard;
mod init;
mod journal;
mod links;
mod pull;
mod release;
mod repair;
mod status;
mod steps;
mod sync;
mod watch;
mod watcher;

#[cfg(test)]
mod tests;

pub use absorb::Kept;
pub use adopt::Preview;
pub use init::LiveCheckout;
pub use links::Applied;
pub use repair::Options as RepairOptions;
pub use steps::{StepEvent, StepsReport};
pub use sync::Plan as SyncPlan;
pub use watcher::{AgentAction, WatcherChange, WatcherReport};

use std::cell::OnceCell;

use dotfiles_core::place::Place;

use crate::args::{Args, Command};
use crate::error::Error;
use crate::external::External;
use crate::outcome::Outcome;
use crate::present::errors;
use crate::system::backups::Backups;
use crate::system::git::Git;
use crate::system::plists::Plists;
use crate::system::watch_state::WatchState;

/// What a command works on, and the outside programs it may use.
pub struct Ctx<'a> {
    /// The repository and home folder.
    pub place: Place,
    /// Homebrew, npm, scripts, launchd, notifications, PATH.
    pub ext: External<'a>,
    /// This program's path, for the watcher agent.
    pub program: String,
    /// This run's backup folder name.
    pub stamp: String,
    /// The repository's working tree, made on first use.
    pub repo_git: OnceCell<Git>,
}

impl Ctx<'_> {
    /// The repository's working tree.
    #[must_use]
    pub fn git(&self) -> &Git {
        self.repo_git.get_or_init(|| Git::new(&self.place.repo))
    }

    /// How messages name the repository online, such as `me/my-dotfiles`.
    #[must_use]
    pub fn remote(&self) -> String {
        dotfiles_core::changes::repo_name(self.git().remote_url().as_deref())
    }

    /// This run's backup folder.
    #[must_use]
    pub fn backups(&self) -> Backups {
        Backups::new(&self.place.home, &self.stamp)
    }

    /// The watcher's saved state.
    #[must_use]
    pub fn watch_state(&self) -> WatchState {
        WatchState::new(&self.place.home)
    }

    /// The agent plists.
    #[must_use]
    pub fn plists(&self) -> Plists {
        Plists::new(&self.place.home)
    }
}

/// Runs `args`'s command into `out`.
pub fn run(args: &Args, ctx: &Ctx<'_>, out: &mut Outcome) {
    let opts = RepairOptions {
        dry_run: args.dry_run,
        no_watcher: args.no_watcher,
        since: None,
    };
    let result = match &args.command {
        Command::Init(url) => init::init(ctx, url, &opts, out),
        Command::Repair => repair::repair(ctx, &opts, out),
        Command::Link(paths) => adopt::link(ctx, paths, args.as_path.as_deref(), args.dry_run, out),
        Command::Unlink(paths) => release::unlink(ctx, paths, args.dry_run, out),
        Command::Sync => sync::sync(ctx, out),
        Command::Status => status::status(ctx, args.links, out),
        Command::Diff(paths) => diff::diff(ctx, paths, out),
        Command::Discard(paths) => discard::discard(ctx, paths, out),
        Command::Check => check::check(ctx, out),
        Command::Watch(arg) => watch::watch(ctx, *arg, args.dry_run, out),
        Command::Help | Command::Version => Ok(()),
    };
    if let Err(e) = result {
        out.append(errors::outcome(&e));
    }
}

/// Refuses `what`, a real change, on a development copy of the real home:
/// real changes run only on the live checkout.
///
/// # Errors
/// [`Error::NotLiveCheckout`], with what the user needs to set it up.
fn require_live(ctx: &Ctx<'_>, what: &'static str) -> Result<(), Error> {
    let place = &ctx.place;
    if !place.is_development_copy() {
        return Ok(());
    }
    Err(Error::NotLiveCheckout {
        what,
        live: place.live_dir(),
        repo: place.repo.clone(),
        url: ctx.git().remote_url(),
    })
}
