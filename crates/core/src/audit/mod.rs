//! The repository audit behind `dotfiles check`: a valid manifest whose sources
//! exist, no credentials or tokens, home paths outside the reviewed list (as
//! notes), a README in every folder (when asked), every file in a covered folder
//! linked, valid Brewfiles, and pattern limits. Pure: the caller lists the files.

mod finding;
mod layout;
mod patterns;
mod secrets;

pub use finding::{Finding, FindingKind};

use crate::manifest::{Manifest, ManifestError, StepKind};

/// A file in the repository working tree.
#[derive(Debug, Clone)]
pub struct RepoFile {
    /// Path relative to the repository root.
    pub path: String,
    /// The text, or `None` for binary or unreadable files.
    pub text: Option<String>,
}

/// Runs every rule. `manifest` is the parsed manifest or why it is invalid;
/// `source_exists` says whether a link source exists.
pub fn audit(
    manifest: Result<&Manifest, &ManifestError>,
    files: &[RepoFile],
    source_exists: impl Fn(&str) -> bool,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    match manifest {
        Ok(m) => findings.extend(
            m.links
                .iter()
                .filter(|l| !source_exists(&l.source))
                .map(|l| Finding::file(&l.source, FindingKind::MissingSource)),
        ),
        Err(e) => findings.push(Finding::file("", FindingKind::InvalidManifest(e.clone()))),
    }
    findings.extend(secrets::sensitive_names(files));
    findings.extend(secrets::tokens(files));
    let allowed: Vec<&str> = manifest
        .map(|m| {
            m.check
                .allow_machine_paths
                .iter()
                .map(|a| a.path.as_str())
                .collect()
        })
        .unwrap_or_default();
    findings.extend(secrets::machine_paths(files, &allowed));
    if let Ok(m) = manifest {
        if m.check.require_readmes {
            findings.extend(layout::missing_readmes(files));
        }
        findings.extend(layout::uncovered(files, m));
        for b in brewfiles(m) {
            if let Some(f) = files.iter().find(|f| f.path == b) {
                findings.extend(layout::brewfile(f));
            }
        }
        findings.extend(limits(files, m));
    }
    findings
}

/// What keeps files out of the repository: secret-looking names, `.ssh`,
/// and tokens. Home paths are not among them: they are only a note.
#[must_use]
pub fn screen(files: &[RepoFile]) -> Vec<Finding> {
    let mut findings = secrets::sensitive_names(files);
    findings.extend(secrets::tokens(files));
    findings
}

fn brewfiles(m: &Manifest) -> Vec<String> {
    let mut list: Vec<String> = m
        .steps
        .iter()
        .filter_map(|s| match &s.kind {
            StepKind::BrewBundle { file } => Some(file.clone()),
            _ => None,
        })
        .collect();
    for b in &m.check.brewfiles {
        if !list.contains(b) {
            list.push(b.clone());
        }
    }
    list
}

/// Pattern limits: each listed file may hold the pattern at most `max` times.
#[must_use]
pub fn limits(files: &[RepoFile], m: &Manifest) -> Vec<Finding> {
    let mut out = Vec::new();
    for limit in &m.check.limits {
        for path in &limit.files {
            let text = files
                .iter()
                .find(|f| &f.path == path)
                .and_then(|f| f.text.as_deref());
            let Some(text) = text else { continue };
            let count = text.matches(limit.pattern.as_str()).count();
            if count > limit.max {
                out.push(Finding::file(
                    path,
                    FindingKind::OverLimit {
                        pattern: limit.pattern.clone(),
                        count,
                        max: limit.max,
                        advice: limit.message.clone(),
                    },
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
