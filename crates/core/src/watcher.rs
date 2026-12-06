//! The watcher: what the user chose, what that means now, and its state.

use crate::interval::{Interval, Preference};

/// What to do with the watcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Keep the saved choice (install does this).
    Saved,
    /// Turn it on at the saved or default interval.
    On,
    /// Turn it off and remember that.
    Off,
    /// Turn it on at this interval.
    Every(Interval),
}

/// What a choice means, given the saved preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Turn it off.
    Off,
    /// It was turned off earlier; leave it off.
    StaysOff,
    /// On at this interval.
    On(Interval),
}

/// Resolves `choice` against the `saved` preference and the manifest's `default`.
#[must_use]
pub fn resolve(choice: Choice, saved: Option<Preference>, default: Interval) -> Wanted {
    match (choice, saved) {
        (Choice::Off, _) => Wanted::Off,
        (Choice::Saved, Some(Preference::Disabled)) => Wanted::StaysOff,
        (Choice::Every(i), _) | (Choice::On | Choice::Saved, Some(Preference::Every(i))) => {
            Wanted::On(i)
        }
        (Choice::On | Choice::Saved, _) => Wanted::On(default),
    }
}

/// Whether the agent is there and loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState {
    /// No plist.
    NotInstalled,
    /// A plist, on an alternate home (launchd is not asked).
    Installed,
    /// A plist, loaded by launchd.
    Loaded,
    /// A plist that launchd has not loaded.
    NotLoaded,
}

impl AgentState {
    /// The state from whether a plist is there and, when launchd was asked,
    /// whether it is loaded.
    #[must_use]
    pub fn of(installed: bool, loaded: Option<bool>) -> Self {
        match (installed, loaded) {
            (false, _) => Self::NotInstalled,
            (true, None) => Self::Installed,
            (true, Some(true)) => Self::Loaded,
            (true, Some(false)) => Self::NotLoaded,
        }
    }
}

/// The saved choice and the agent's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatcherState {
    /// The saved choice, if any.
    pub preference: Option<Preference>,
    /// The interval install uses when there is no choice.
    pub default: Interval,
    /// The agent.
    pub agent: AgentState,
}

impl WatcherState {
    /// True when the watcher is as chosen.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.preference == Some(Preference::Disabled)
            || matches!(self.agent, AgentState::Installed | AgentState::Loaded)
    }
}

/// Commits that are not on the remote yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unpushed {
    /// This many commits beyond the upstream or the remote's default branch.
    Commits(u64),
    /// There is a remote but no branch to compare with.
    NotPushed,
}

impl Default for Unpushed {
    fn default() -> Self {
        Self::Commits(0)
    }
}

/// What is pending in the repository, for the watcher's notification.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pending {
    /// Uncommitted changes.
    pub uncommitted: usize,
    /// Unpushed commits.
    pub unpushed: Unpushed,
    /// Audit problems.
    pub problems: usize,
}

impl Pending {
    /// True when nothing is pending.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_choices() {
        let (h1, h3) = (Interval::H1, Interval::H3);
        let off = Some(Preference::Disabled);
        assert_eq!(resolve(Choice::Saved, off, h1), Wanted::StaysOff);
        assert_eq!(resolve(Choice::On, off, h1), Wanted::On(h1));
        assert_eq!(
            resolve(Choice::Saved, Some(Preference::Every(h3)), h1),
            Wanted::On(h3)
        );
        assert_eq!(resolve(Choice::Every(h3), off, h1), Wanted::On(h3));
        assert_eq!(resolve(Choice::Off, None, h1), Wanted::Off);
        assert_eq!(resolve(Choice::Saved, None, h1), Wanted::On(h1));
    }

    #[test]
    fn a_state_is_ok_when_as_chosen() {
        let state = |preference, agent| WatcherState {
            preference,
            default: Interval::H1,
            agent,
        };
        assert!(state(Some(Preference::Disabled), AgentState::NotInstalled).ok());
        assert!(!state(None, AgentState::NotLoaded).ok());
        assert!(state(None, AgentState::of(true, None)).ok());
        assert_eq!(AgentState::of(true, Some(false)), AgentState::NotLoaded);
    }
}
