//! What the audit found.

use crate::manifest::ManifestError;

/// One problem in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file or folder, relative to the repository (empty for the manifest).
    pub path: String,
    /// The 1-based line, when the problem is on one.
    pub line: Option<usize>,
    /// What is wrong.
    pub kind: FindingKind,
}

impl Finding {
    /// A finding about a whole file or folder.
    #[must_use]
    pub fn file(path: &str, kind: FindingKind) -> Self {
        Self {
            path: path.into(),
            line: None,
            kind,
        }
    }

    /// A finding on one line of a file.
    #[must_use]
    pub fn at(path: &str, line: usize, kind: FindingKind) -> Self {
        Self {
            path: path.into(),
            line: Some(line),
            kind,
        }
    }
}

/// The kinds of problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingKind {
    /// The manifest is not valid.
    InvalidManifest(ManifestError),
    /// A link source does not exist (the path is the source).
    MissingSource,
    /// A credentials-like file name.
    SensitiveName,
    /// A file under a `.ssh` folder.
    UnderSsh,
    /// A token-like string; the name of the pattern, never the secret.
    Token(&'static str),
    /// A `/Users/<name>` path outside the allowed files. Only a note: the
    /// same user's Macs share the home path.
    MachinePath,
    /// A folder without a README.md.
    NoReadme,
    /// A file in a covered folder that no link covers.
    NotCovered,
    /// A Brewfile line that is not brew, cask, tap, comment, or blank.
    BrewfileLine,
    /// A pattern appears more often than allowed.
    OverLimit {
        /// The pattern.
        pattern: String,
        /// How often it appears.
        count: usize,
        /// The most allowed.
        max: usize,
        /// What to do about it (may be empty).
        advice: String,
    },
}

impl FindingKind {
    /// True for what is worth knowing but not a problem: `check` still passes.
    #[must_use]
    pub fn is_note(&self) -> bool {
        matches!(self, Self::MachinePath)
    }
}
