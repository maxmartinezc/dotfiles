//! The watcher agent: its state, and turning it on or off.

use std::path::PathBuf;

use dotfiles_core::interval::{Interval, Preference};
use dotfiles_core::plist::{self, LEGACY_LABELS, WATCH_LABEL};
use dotfiles_core::watcher::{AgentState, Choice, Wanted, WatcherState, resolve};

use super::Ctx;
use crate::error::Error;

/// What happened to the agent plist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    /// Already as wanted.
    Unchanged,
    /// A dry run would write it.
    WouldWrite,
    /// Written; `loaded` is false on an alternate home.
    Written {
        /// Whether launchd loaded it.
        loaded: bool,
    },
}

/// What happened to the watcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatcherChange {
    /// It was turned off earlier and stays off.
    KeptOff {
        /// A plist is still there.
        installed: bool,
    },
    /// Turned off (or would be, on a dry run).
    TurnedOff {
        /// The plist removed.
        plist: PathBuf,
    },
    /// On at this interval.
    On {
        /// The interval.
        interval: Interval,
        /// The plist.
        plist: PathBuf,
        /// What happened to it.
        action: AgentAction,
        /// Where a plist that was not ours was saved.
        foreign_saved: Option<PathBuf>,
    },
}

/// What a watcher change did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatcherReport {
    /// True on a dry run.
    pub dry: bool,
    /// Old agents removed (or that would be).
    pub legacy: Vec<&'static str>,
    /// The change.
    pub change: WatcherChange,
}

impl WatcherReport {
    /// True when the agent was written.
    #[must_use]
    pub fn written(&self) -> bool {
        matches!(
            self.change,
            WatcherChange::On {
                action: AgentAction::Written { .. },
                ..
            }
        )
    }
}

/// The saved choice, if any and readable.
fn saved(ctx: &Ctx<'_>) -> Option<Preference> {
    ctx.watch_state()
        .preference()
        .and_then(|t| Preference::parse(&t))
}

/// The watcher's current state; `default` is the manifest's interval.
#[must_use]
pub fn state(ctx: &Ctx<'_>, default: Interval) -> WatcherState {
    let installed = ctx.plists().read(WATCH_LABEL).is_some();
    let loaded = if installed {
        ctx.ext.launchd.loaded(WATCH_LABEL)
    } else {
        None
    };
    WatcherState {
        preference: saved(ctx),
        default,
        agent: AgentState::of(installed, loaded),
    }
}

/// Applies `choice`; `default` is the manifest's interval.
///
/// # Errors
/// [`Error::Watcher`] when the agent cannot be written or loaded.
pub fn apply(
    ctx: &Ctx<'_>,
    choice: Choice,
    default: Interval,
    dry: bool,
) -> Result<WatcherReport, Error> {
    let change = match resolve(choice, saved(ctx), default) {
        Wanted::StaysOff => {
            let installed = ctx.plists().read(WATCH_LABEL).is_some();
            return Ok(WatcherReport {
                dry,
                legacy: Vec::new(),
                change: WatcherChange::KeptOff { installed },
            });
        }
        Wanted::Off => None,
        Wanted::On(i) => Some(i),
    };
    let legacy = remove_legacy(ctx, dry);
    let change = match change {
        None => turn_off(ctx, dry)?,
        Some(interval) => turn_on(ctx, interval, dry).map_err(Error::Watcher)?,
    };
    Ok(WatcherReport {
        dry,
        legacy,
        change,
    })
}

fn remove_legacy(ctx: &Ctx<'_>, dry: bool) -> Vec<&'static str> {
    let found: Vec<&'static str> = LEGACY_LABELS
        .into_iter()
        .filter(|l| ctx.plists().read(l).is_some())
        .collect();
    if !dry {
        for label in &found {
            uninstall(ctx, label);
        }
    }
    found
}

fn uninstall(ctx: &Ctx<'_>, label: &str) {
    ctx.ext.launchd.unload(label);
    ctx.plists().remove(label);
}

fn turn_off(ctx: &Ctx<'_>, dry: bool) -> Result<WatcherChange, Error> {
    if !dry {
        uninstall(ctx, WATCH_LABEL);
        let state = ctx.watch_state();
        state.clear_notified();
        state
            .save_preference(Preference::Disabled.as_saved())
            .map_err(Error::Watcher)?;
    }
    Ok(WatcherChange::TurnedOff {
        plist: ctx.plists().path(WATCH_LABEL),
    })
}

fn turn_on(ctx: &Ctx<'_>, interval: Interval, dry: bool) -> Result<WatcherChange, String> {
    let plists = ctx.plists();
    let path = plists.path(WATCH_LABEL);
    let wanted = plist::render(
        &ctx.program,
        &ctx.place.repo.to_string_lossy(),
        interval.seconds(),
    );
    let current = plists.read(WATCH_LABEL);
    let loaded = ctx.ext.launchd.loaded(WATCH_LABEL) != Some(false);
    let on = |action, foreign_saved| WatcherChange::On {
        interval,
        plist: path.clone(),
        action,
        foreign_saved,
    };
    let unchanged = current.as_deref() == Some(wanted.as_str()) && loaded;
    if dry {
        let action = if unchanged {
            AgentAction::Unchanged
        } else {
            AgentAction::WouldWrite
        };
        return Ok(on(action, None));
    }
    ctx.watch_state()
        .save_preference(Preference::Every(interval).as_saved())?;
    if unchanged {
        return Ok(on(AgentAction::Unchanged, None));
    }
    // Save a plist that is not ours; our own is just replaced.
    let foreign_saved = match &current {
        Some(text) if !text.contains(WATCH_LABEL) => Some(ctx.backups().save(&path)?),
        _ => None,
    };
    plists.write(WATCH_LABEL, &wanted)?;
    ctx.ext.launchd.unload(WATCH_LABEL);
    let loaded = ctx.ext.launchd.load(WATCH_LABEL, &path)?;
    if loaded && ctx.ext.launchd.loaded(WATCH_LABEL) == Some(false) {
        return Err("the watcher agent did not load".into());
    }
    Ok(on(AgentAction::Written { loaded }, foreign_saved))
}
