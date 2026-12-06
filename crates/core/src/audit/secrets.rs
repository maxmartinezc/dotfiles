//! Credentials, tokens, and machine-specific paths.

use super::patterns::{TOKENS, machine_path};
use super::{Finding, FindingKind, RepoFile};

const SENSITIVE_EXACT: [&str; 11] = [
    ".npmrc",
    ".netrc",
    ".env",
    "id_rsa",
    "id_ed25519",
    "credentials",
    "secrets",
    "auth.json",
    "id_ecdsa",
    "id_dsa",
    ".pgpass",
];
const SENSITIVE_PREFIX: [&str; 6] = [
    ".env.",
    "id_rsa.",
    "id_ed25519.",
    "credentials.",
    "secrets.",
    "id_ecdsa.",
];
const SENSITIVE_SUFFIX: [&str; 4] = [".pem", ".p12", ".pfx", ".key"];

pub(super) fn sensitive_names(files: &[RepoFile]) -> Vec<Finding> {
    let mut out = Vec::new();
    for f in files {
        let base = f.path.rsplit('/').next().unwrap_or(&f.path);
        if SENSITIVE_EXACT.contains(&base)
            || SENSITIVE_PREFIX.iter().any(|p| base.starts_with(p))
            || SENSITIVE_SUFFIX.iter().any(|s| base.ends_with(s))
        {
            out.push(Finding::file(&f.path, FindingKind::SensitiveName));
        }
        if format!("/{}", f.path).contains("/.ssh/") {
            out.push(Finding::file(&f.path, FindingKind::UnderSsh));
        }
    }
    out
}

/// The first line (1-based) where `matches` holds.
fn first_line(text: &str, matches: impl Fn(&str) -> bool) -> Option<usize> {
    text.lines().position(matches).map(|i| i + 1)
}

/// Token-like strings, by pattern then file. The secret itself is never kept.
pub(super) fn tokens(files: &[RepoFile]) -> Vec<Finding> {
    TOKENS
        .iter()
        .flat_map(|(name, matches)| {
            files.iter().filter_map(move |f| {
                let n = first_line(f.text.as_deref()?, matches)?;
                Some(Finding::at(&f.path, n, FindingKind::Token(name)))
            })
        })
        .collect()
}

pub(super) fn machine_paths(files: &[RepoFile], allowed: &[&str]) -> Vec<Finding> {
    files
        .iter()
        .filter(|f| !allowed.contains(&f.path.as_str()))
        .filter_map(|f| {
            let n = first_line(f.text.as_deref()?, machine_path)?;
            Some(Finding::at(&f.path, n, FindingKind::MachinePath))
        })
        .collect()
}
