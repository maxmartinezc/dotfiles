//! The repository's manifest and files.

use std::fs;
use std::path::Path;

use dotfiles_core::audit::RepoFile;
use dotfiles_core::manifest::{FILE_NAME, Manifest};

use super::git::Git;
use crate::error::Error;

/// Reads and parses the manifest.
///
/// # Errors
/// [`Error::ManifestUnreadable`] or [`Error::Manifest`].
pub fn manifest(repo: &Path) -> Result<Manifest, Error> {
    let path = repo.join(FILE_NAME);
    let text = fs::read_to_string(&path).map_err(|e| Error::ManifestUnreadable {
        reason: format!("{}: {e}", path.display()),
    })?;
    Manifest::parse(&text).map_err(Error::Manifest)
}

/// The manifest's text, or why it cannot be read (the audit reports both).
///
/// # Errors
/// The file system's message.
pub fn manifest_text(repo: &Path) -> Result<String, String> {
    fs::read_to_string(repo.join(FILE_NAME)).map_err(|e| e.to_string())
}

/// Every file Git lists, with its text.
///
/// # Errors
/// [`Error::NotARepo`] when Git cannot list them.
pub fn files(repo: &Path) -> Result<Vec<RepoFile>, Error> {
    let paths = Git::new(repo)
        .files()
        .ok_or_else(|| Error::NotARepo(repo.to_path_buf()))?;
    Ok(paths.into_iter().map(|p| file(repo, p)).collect())
}

/// The file at `path`, with its text when it is readable and not binary.
#[must_use]
pub fn file(repo: &Path, path: String) -> RepoFile {
    let text = read(repo, &path).and_then(text);
    RepoFile { path, text }
}

/// `bytes` as text, or `None` when they are binary (or not UTF-8), which the
/// audit then does not read.
#[must_use]
pub fn text(bytes: Vec<u8>) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// The bytes of `path`.
#[must_use]
pub fn read(repo: &Path, path: &str) -> Option<Vec<u8>> {
    fs::read(repo.join(path)).ok()
}

/// Writes the manifest's text.
///
/// # Errors
/// The file system's message.
pub fn write_manifest(repo: &Path, text: &str) -> Result<(), String> {
    fs::write(repo.join(FILE_NAME), text).map_err(|e| e.to_string())
}
