//! READMEs, link coverage, and Brewfile syntax.

use std::collections::BTreeSet;

use super::{Finding, FindingKind, RepoFile};
use crate::manifest::Manifest;

pub(super) fn missing_readmes(files: &[RepoFile]) -> Vec<Finding> {
    let paths: BTreeSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
    let mut dirs = BTreeSet::new();
    for f in files {
        let mut p = f.path.as_str();
        while let Some((parent, _)) = p.rsplit_once('/') {
            dirs.insert(parent);
            p = parent;
        }
    }
    dirs.into_iter()
        .filter(|d| !paths.contains(format!("{d}/README.md").as_str()))
        .map(|d| Finding::file(d, FindingKind::NoReadme))
        .collect()
}

pub(super) fn uncovered(files: &[RepoFile], m: &Manifest) -> Vec<Finding> {
    let inside = |path: &str, dir: &str| path.starts_with(&format!("{dir}/"));
    files
        .iter()
        .filter(|f| m.check.covered.iter().any(|c| inside(&f.path, c)))
        .filter(|f| !f.path.ends_with("/README.md"))
        .filter(|f| {
            !m.links
                .iter()
                .any(|l| f.path == l.source || inside(&f.path, &l.source))
        })
        .map(|f| Finding::file(&f.path, FindingKind::NotCovered))
        .collect()
}

pub(super) fn brewfile(f: &RepoFile) -> Vec<Finding> {
    let Some(text) = f.text.as_deref() else {
        return Vec::new();
    };
    let ok = |line: &str| {
        line.is_empty()
            || ["#", "brew \"", "cask \"", "tap \""]
                .iter()
                .any(|p| line.starts_with(p))
    };
    text.lines()
        .enumerate()
        .filter(|(_, line)| !ok(line))
        .map(|(i, _)| Finding::at(&f.path, i + 1, FindingKind::BrewfileLine))
        .collect()
}
