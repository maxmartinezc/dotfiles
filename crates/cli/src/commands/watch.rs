//! `dotfiles watch`: show, change, or run the watcher.

use dotfiles_core::fingerprint::Fingerprint;
use dotfiles_core::paths::tilde;
use dotfiles_core::watcher::{Choice, Pending};

use super::{Ctx, check, require_live, watcher};
use crate::args::WatchArg;
use crate::error::Error;
use crate::outcome::{Outcome, PROGRAM};
use crate::present::watcher as present;
use crate::system::repo;

/// Runs a watch command.
///
/// # Errors
/// The manifest's error, a refusal outside the live checkout, or a watcher failure.
pub fn watch(ctx: &Ctx<'_>, arg: WatchArg, dry: bool, out: &mut Outcome) -> Result<(), Error> {
    let choice = match arg {
        WatchArg::Run => {
            run_once(ctx, dry, out);
            return Ok(());
        }
        WatchArg::Status => {
            let manifest = repo::manifest(&ctx.place.repo)?;
            let state = watcher::state(ctx, manifest.watcher_default);
            out.say(format!("Watcher: {}", present::state(state)));
            return Ok(());
        }
        WatchArg::On => Choice::On,
        WatchArg::Off => Choice::Off,
        WatchArg::Every(i) => Choice::Every(i),
    };
    let manifest = repo::manifest(&ctx.place.repo)?;
    if !dry {
        require_live(ctx, "watch")?;
    }
    let report = watcher::apply(ctx, choice, manifest.watcher_default, dry)?;
    out.append(present::report(&report));
    Ok(())
}

/// One check, as the launchd agent runs it: announce uncommitted changes,
/// unpushed commits, and audit problems once per state. `dry` prints instead
/// of notifying. Reads local Git state only: no fetch, never commits or pushes.
fn run_once(ctx: &Ctx<'_>, dry: bool, out: &mut Outcome) {
    let git = ctx.git();
    let state = ctx.watch_state();
    let mut findings = check::findings(ctx).map(|(f, _)| f).unwrap_or_default();
    findings.retain(|f| !f.kind.is_note());
    let pending = Pending {
        uncommitted: git.dirty().len(),
        unpushed: git.unpushed(),
        problems: findings.len(),
    };
    if pending.is_clean() {
        state.clear_notified();
        return;
    }
    let mut fp = Fingerprint::default();
    fp.add(&git.pending_state());
    fp.add(format!("{pending:?}").as_bytes());
    fp.add(format!("{findings:?}").as_bytes());
    let fingerprint = fp.hex();
    if state.notified().as_deref() == Some(fingerprint.as_str()) {
        return;
    }
    let subtitle = tilde(&ctx.place.repo, &ctx.place.home);
    let message = present::pending(&pending);
    if dry {
        out.say(format!(
            "Would notify [{PROGRAM}]\n  {subtitle}\n  {message}"
        ));
    } else if let Err(e) = ctx.ext.notifier.notify(PROGRAM, &subtitle, &message) {
        out.warn(format!("{PROGRAM}: could not notify: {e}"));
    }
    state.save_notified(&fingerprint);
}
