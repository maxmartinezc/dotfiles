//! Why a manifest is not valid.

use std::fmt;

use crate::interval::Interval;
use crate::paths::PathError;

/// A problem in `dotfiles.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// Not valid TOML, or a key or type the format does not have.
    Syntax(String),
    /// A path field is not acceptable.
    Path {
        /// Where: `link 2`, `step 'x'`, `check`, ...
        at: String,
        /// The field.
        field: &'static str,
        /// What is wrong.
        error: PathError,
    },
    /// Two links share a target.
    DuplicateTarget {
        /// Which link.
        at: String,
        /// The target.
        target: String,
    },
    /// Two steps share a name.
    DuplicateStep(String),
    /// A step or to-do has an empty name or text.
    Empty(&'static str),
    /// A step needs a step that is not before it.
    UnknownNeed {
        /// The step.
        step: String,
        /// The missing step.
        need: String,
    },
    /// A command name contains `/` or spaces.
    NotACommand {
        /// Where.
        at: String,
        /// The text.
        name: String,
    },
    /// A step lacks a field its kind needs.
    Missing {
        /// The step.
        step: String,
        /// The field.
        field: &'static str,
    },
    /// A step sets a field its kind does not use.
    NotForKind {
        /// The step.
        step: String,
        /// The field.
        field: &'static str,
        /// The kind.
        kind: String,
    },
    /// A step's kind is unknown.
    UnknownKind {
        /// The step.
        step: String,
        /// The kind.
        kind: String,
    },
    /// The watcher default is not an interval.
    BadInterval(String),
    /// An allowed machine path has no reason.
    NoReason(String),
    /// A limit's pattern is empty.
    EmptyPattern,
    /// A to-do's `unless_exists` does not start with `~/`.
    NotUnderHome(String),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(m) => f.write_str(m),
            Self::Path { at, field, error } => write!(f, "{at} {field}: {error}"),
            Self::DuplicateTarget { at, target } => write!(f, "{at}: duplicate target '{target}'"),
            Self::DuplicateStep(s) => write!(f, "step '{s}': duplicate name"),
            Self::Empty(what) => write!(f, "{what}: must not be empty"),
            Self::UnknownNeed { step, need } => {
                write!(
                    f,
                    "step '{step}': needs '{need}', which is not an earlier step"
                )
            }
            Self::NotACommand { at, name } => write!(f, "{at}: '{name}' is not a command name"),
            Self::Missing { step, field } => write!(f, "step '{step}': missing '{field}'"),
            Self::NotForKind { step, field, kind } => {
                write!(
                    f,
                    "step '{step}': '{field}' does not apply to kind '{kind}'"
                )
            }
            Self::UnknownKind { step, kind } => write!(
                f,
                "step '{step}': unknown kind '{kind}' (expected brew-bundle, script, or npm-global)"
            ),
            Self::BadInterval(v) => {
                write!(
                    f,
                    "watcher.default: expected one of {} (got '{v}')",
                    Interval::choices()
                )
            }
            Self::NoReason(p) => write!(f, "check.allow '{p}': give a reason"),
            Self::EmptyPattern => f.write_str("check.limit: pattern must not be empty"),
            Self::NotUnderHome(t) => write!(f, "todo '{t}': unless_exists must start with ~/"),
        }
    }
}

impl std::error::Error for ManifestError {}
