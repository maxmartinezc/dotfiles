//! How often the watcher checks the repository.

use std::fmt;

/// One of the supported watcher intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interval {
    /// Every 30 minutes.
    Min30,
    /// Every hour (the default).
    H1,
    /// Every 3 hours.
    H3,
    /// Every 5 hours.
    H5,
    /// Every 8 hours.
    H8,
}

impl Interval {
    /// All intervals, shortest first.
    pub const ALL: [Self; 5] = [Self::Min30, Self::H1, Self::H3, Self::H5, Self::H8];

    /// Parses `30m`, `1h`, `3h`, `5h`, or `8h`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.label() == text)
    }

    /// The written form, such as `1h`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Min30 => "30m",
            Self::H1 => "1h",
            Self::H3 => "3h",
            Self::H5 => "5h",
            Self::H8 => "8h",
        }
    }

    /// The interval in seconds, for launchd.
    #[must_use]
    pub const fn seconds(self) -> u32 {
        match self {
            Self::Min30 => 1800,
            Self::H1 => 3600,
            Self::H3 => 10_800,
            Self::H5 => 18_000,
            Self::H8 => 28_800,
        }
    }

    /// The choices, for messages: `30m 1h 3h 5h 8h`.
    #[must_use]
    pub fn choices() -> String {
        Self::ALL.map(Self::label).join(" ")
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// The saved watcher choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preference {
    /// The user turned the watcher off.
    Disabled,
    /// The watcher runs at this interval.
    Every(Interval),
}

impl Preference {
    /// Parses the saved preference file; unknown content means no choice.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let value = text.trim();
        if value == "disabled" {
            Some(Self::Disabled)
        } else {
            Interval::parse(value).map(Self::Every)
        }
    }

    /// The text saved in the preference file.
    #[must_use]
    pub fn as_saved(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Every(i) => i.label(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for i in Interval::ALL {
            assert_eq!(Interval::parse(i.label()), Some(i));
        }
        assert_eq!(Interval::parse("2h"), None);
        assert_eq!(Preference::parse(" disabled\n"), Some(Preference::Disabled));
        assert_eq!(
            Preference::parse("3h"),
            Some(Preference::Every(Interval::H3))
        );
        assert_eq!(Preference::parse("junk"), None);
    }
}
