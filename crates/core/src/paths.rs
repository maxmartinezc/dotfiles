//! Paths written in the manifest: relative paths inside the repository or the
//! home folder, and `~/` paths for things that live under the home folder.

use std::fmt;
use std::path::{Path, PathBuf};

/// Why a manifest path is not acceptable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// The path is empty.
    Empty,
    /// The path starts with `/`.
    Absolute(String),
    /// The path has a `..`, `.`, or empty part.
    DotParts(String),
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("path must not be empty"),
            Self::Absolute(p) => write!(f, "'{p}' must be relative, without a leading '/'"),
            Self::DotParts(p) => write!(f, "'{p}' must not contain '..', '.', or empty parts"),
        }
    }
}

impl std::error::Error for PathError {}

/// Checks a manifest path: relative, no `..`, no `.`, no empty parts.
///
/// # Errors
/// Returns what is wrong with the path.
pub fn validate_relative(path: &str) -> Result<(), PathError> {
    if path.is_empty() {
        return Err(PathError::Empty);
    }
    if path.starts_with('/') {
        return Err(PathError::Absolute(path.to_string()));
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(PathError::DotParts(path.to_string()));
    }
    Ok(())
}

/// A path that is either inside the repository or, written `~/...`, under home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Anchored {
    /// Relative to the repository root.
    Repo(String),
    /// Relative to the home folder (written `~/...` in the manifest).
    Home(String),
}

impl Anchored {
    /// Parses and validates a manifest path that may start with `~/`.
    ///
    /// # Errors
    /// Returns what is wrong with the path.
    pub fn parse(text: &str) -> Result<Self, PathError> {
        if let Some(rest) = text.strip_prefix("~/") {
            validate_relative(rest)?;
            Ok(Self::Home(rest.to_string()))
        } else {
            validate_relative(text)?;
            Ok(Self::Repo(text.to_string()))
        }
    }

    /// The absolute path, given the repository and home folders.
    #[must_use]
    pub fn resolve(&self, repo: &Path, home: &Path) -> PathBuf {
        match self {
            Self::Repo(p) => repo.join(p),
            Self::Home(p) => home.join(p),
        }
    }
}

/// Shows a path with the home folder written as `~`.
#[must_use]
pub fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// True when the relative path `inner` is `outer` or inside it.
#[must_use]
pub fn at_or_inside(outer: &str, inner: &str) -> bool {
    inner == outer || inner.starts_with(&format!("{outer}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_or_inside_needs_a_whole_folder_name() {
        assert!(at_or_inside(".app", ".app"));
        assert!(at_or_inside(".app", ".app/prefs.json"));
        assert!(!at_or_inside(".app", ".apple/x"));
        assert!(!at_or_inside(".app/x", ".app"));
    }

    #[test]
    fn rejects_unsafe_paths() {
        assert_eq!(validate_relative(""), Err(PathError::Empty));
        assert_eq!(
            validate_relative("/etc"),
            Err(PathError::Absolute("/etc".into()))
        );
        for bad in ["a/../b", "./a", "a//b", "a/"] {
            assert!(
                matches!(validate_relative(bad), Err(PathError::DotParts(_))),
                "{bad}"
            );
        }
        assert!(validate_relative("Library/Application Support/x.json").is_ok());
    }

    #[test]
    fn anchors_home_paths() {
        assert_eq!(
            Anchored::parse("~/.config/x"),
            Ok(Anchored::Home(".config/x".into()))
        );
        assert_eq!(
            Anchored::parse("scripts/x.sh"),
            Ok(Anchored::Repo("scripts/x.sh".into()))
        );
        assert!(Anchored::parse("~/../x").is_err());
    }

    #[test]
    fn writes_home_as_tilde() {
        assert_eq!(tilde(Path::new("/h/a/b"), Path::new("/h")), "~/a/b");
        assert_eq!(tilde(Path::new("/x"), Path::new("/h")), "/x");
    }
}
