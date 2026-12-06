//! The watcher's state and changes.

use std::path::Path;

use dotfiles_core::watcher::{AgentState, Pending, Unpushed, WatcherState};

use crate::commands::{AgentAction, WatcherChange, WatcherReport};
use dotfiles_core::interval::{Interval, Preference};

use crate::outcome::{Outcome, PROGRAM};

/// The watcher's state in words, such as `every 1h (installed and loaded)`.
#[must_use]
pub fn state(state: WatcherState) -> String {
    let agent = match state.agent {
        AgentState::NotInstalled => "not installed",
        AgentState::Installed => "installed",
        AgentState::Loaded => "installed and loaded",
        AgentState::NotLoaded => "installed but not loaded",
    };
    let text = match state.preference {
        Some(Preference::Disabled) => format!("turned off ({agent})"),
        None => format!(
            "no saved choice, so install uses every {} ({agent})",
            state.default
        ),
        Some(Preference::Every(i)) => format!("every {i} ({agent})"),
    };
    if state.ok() {
        text
    } else {
        format!("{text}; run: {PROGRAM} install")
    }
}

/// The lines for a watcher change.
#[must_use]
pub fn report(report: &WatcherReport) -> Outcome {
    let mut out = Outcome::default();
    for label in &report.legacy {
        let verb = if report.dry {
            "would remove"
        } else {
            "removed"
        };
        out.say(format!("Watcher: {verb} the old agent {label}"));
    }
    match &report.change {
        WatcherChange::KeptOff { installed } => {
            let note = if *installed {
                format!(" (a watcher is still installed; run '{PROGRAM} watch off' to remove it)")
            } else {
                String::new()
            };
            out.say(format!(
                "Watcher: disabled earlier; run '{PROGRAM} watch on' to enable it again{note}"
            ));
        }
        WatcherChange::TurnedOff { plist } if report.dry => {
            out.say(format!(
                "Watcher: would turn off and remove {}",
                plist.display()
            ));
        }
        WatcherChange::TurnedOff { .. } => {
            out.say(format!(
                "Watcher: turning off (remembered; '{PROGRAM} watch on' turns it back on)"
            ));
        }
        WatcherChange::On {
            interval,
            plist,
            action,
            foreign_saved,
        } => {
            out.stdout.extend(turned_on(
                *interval,
                plist,
                *action,
                foreign_saved.as_deref(),
            ));
        }
    }
    out
}

/// The lines for a watcher that is on.
fn turned_on(
    interval: Interval,
    plist: &Path,
    action: AgentAction,
    saved: Option<&Path>,
) -> Vec<String> {
    let p = plist.display();
    let mut lines = vec![match action {
        AgentAction::Unchanged => format!("Watcher already installed: every {interval}"),
        AgentAction::WouldWrite => format!("Watcher: would install {p} (every {interval})"),
        AgentAction::Written { .. } => format!("Watcher: installing {p} (every {interval})"),
    }];
    if let Some(saved) = saved {
        lines.push(format!(
            "Original watcher plist saved in: {}",
            saved.display()
        ));
    }
    if action == (AgentAction::Written { loaded: false }) {
        lines.push("Watcher plist written but not loaded for alternate home".into());
    }
    lines
}

/// The notification text for what is pending.
#[must_use]
pub fn pending(p: &Pending) -> String {
    let mut parts = Vec::new();
    if p.uncommitted > 0 {
        parts.push(format!("{} uncommitted", p.uncommitted));
    }
    match p.unpushed {
        Unpushed::Commits(0) => {}
        Unpushed::Commits(n) => parts.push(format!("{n} unpushed")),
        Unpushed::NotPushed => parts.push("branch not pushed".into()),
    }
    if p.problems > 0 {
        parts.push(format!("{} check problem(s)", p.problems));
    }
    parts.join(", ")
}
