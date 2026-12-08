//! `unlink`: which `[[link]]` entry a home path belongs to, what in the
//! manifest still uses its source, and the manifest text without the entry.

use std::path::Path;

use crate::manifest::{Link, Manifest, StepKind};
use crate::paths::{Anchored, at_or_inside, under_home};

/// Why a path cannot be unlinked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseRefusal {
    /// It is not inside the home folder.
    OutsideHome,
    /// No `[[link]]` entry has it as its target.
    NotLinked,
    /// It is not (or no longer) the link to the repository file.
    NotItsLink(String),
    /// Something else in the manifest uses the repository file.
    UsedBy(User),
}

/// What in the manifest uses a repository path besides its link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum User {
    /// The setup step of this name.
    Step(String),
    /// The `[check]` rules.
    CheckRules,
    /// A `[[check.limit]]`.
    Limit,
}

/// Finds the entry linking the absolute `path` under `home`.
///
/// # Errors
/// A [`ReleaseRefusal`] when the path is not unlinkable.
pub fn plan(path: &Path, home: &Path, m: &Manifest) -> Result<Link, ReleaseRefusal> {
    let target = under_home(path, home).ok_or(ReleaseRefusal::OutsideHome)?;
    let link = m
        .links
        .iter()
        .find(|l| l.target == target)
        .ok_or(ReleaseRefusal::NotLinked)?;
    if let Some(user) = users(m)
        .into_iter()
        .find(|(_, p)| at_or_inside(&link.source, p))
    {
        return Err(ReleaseRefusal::UsedBy(user.0));
    }
    Ok(link.clone())
}

/// Every repository path the manifest uses besides its links, with what uses it.
fn users(m: &Manifest) -> Vec<(User, String)> {
    let mut out = Vec::new();
    for step in &m.steps {
        let what = User::Step(step.name.clone());
        match &step.kind {
            StepKind::BrewBundle { file } => out.push((what.clone(), file.clone())),
            StepKind::Script {
                run: Anchored::Repo(p),
            } => out.push((what.clone(), p.clone())),
            StepKind::Script {
                run: Anchored::Home(_),
            } => {}
            StepKind::NpmGlobal { version_file, .. } => {
                out.push((what.clone(), version_file.clone()));
            }
        }
        out.extend(step.watch.iter().map(|w| (what.clone(), w.clone())));
    }
    let check = &m.check;
    let rules = check.covered.iter().chain(&check.brewfiles);
    out.extend(rules.map(|p| (User::CheckRules, p.clone())));
    for limit in &check.limits {
        out.extend(limit.files.iter().map(|p| (User::Limit, p.clone())));
    }
    out
}

/// Why the manifest could not be edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// No `[[link]]` entry for this target was found.
    NotFound(String),
    /// The edited manifest no longer parses, or lost other entries.
    Unsafe,
}

/// `text` without the `[[link]]` entries of `links`, checked to still parse
/// with exactly those entries gone.
///
/// # Errors
/// [`EditError`] when an entry is missing or the result is not safe.
pub fn without_entries(text: &str, links: &[Link]) -> Result<String, EditError> {
    let before = Manifest::parse(text).map_err(|_| EditError::Unsafe)?;
    let mut out = text.to_string();
    for l in links {
        out = without_entry(&out, l).ok_or_else(|| EditError::NotFound(l.target.clone()))?;
    }
    match Manifest::parse(&out) {
        Ok(m) if m.links.len() + links.len() == before.links.len() => Ok(out),
        _ => Err(EditError::Unsafe),
    }
}

/// `text` without the `[[link]]` entry for `link`: its header, keys, and the
/// blank lines after it. Comments just above the next table stay with it.
#[must_use]
pub fn without_entry(text: &str, link: &Link) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let is_header = |l: &str| l.trim_start().starts_with('[');
    let headers: Vec<usize> = (0..lines.len()).filter(|&i| is_header(lines[i])).collect();
    for (n, &start) in headers.iter().enumerate() {
        if !lines[start].trim_start().starts_with("[[link]]") {
            continue;
        }
        let next = headers.get(n + 1).copied().unwrap_or(lines.len());
        let body = lines[start + 1..next].join("\n");
        let Ok(table) = body.parse::<toml::Table>() else {
            continue;
        };
        let key = |k: &str| table.get(k).and_then(toml::Value::as_str);
        if key("source") != Some(&link.source) || key("target") != Some(&link.target) {
            continue;
        }
        let mut end = next;
        while next < lines.len() && end > start + 1 && lines[end - 1].trim_start().starts_with('#')
        {
            end -= 1;
        }
        let kept: Vec<&str> = lines[..start]
            .iter()
            .chain(&lines[end..])
            .copied()
            .collect();
        return Some(format!("{}\n", kept.join("\n").trim_end()));
    }
    None
}

/// The commit message for these entries.
#[must_use]
pub fn commit_message(released: &[Link]) -> String {
    let names: Vec<&str> = released.iter().map(|l| l.target.as_str()).collect();
    format!("Unlink {}", names.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{STARTER, link_entry};

    fn manifest_text() -> String {
        format!(
            "{STARTER}{}{}\n# setup\n[[step]]\nname = \"nvim\"\nkind = \"script\"\nrun = \"nvim/setup.sh\"\n{}",
            link_entry(".zshrc", ".zshrc"),
            link_entry("nvim", ".config/nvim"),
            link_entry(".gitconfig", ".gitconfig"),
        )
    }

    #[test]
    fn finds_the_entry_unless_something_uses_it() {
        let m = Manifest::parse(&manifest_text()).unwrap();
        let home = Path::new("/h");
        let zshrc = plan(Path::new("/h/.zshrc"), home, &m).unwrap();
        assert_eq!(zshrc.source, ".zshrc");
        assert_eq!(commit_message(&[zshrc]), "Unlink .zshrc");
        let refuse = |p: &str| plan(Path::new(p), home, &m).unwrap_err();
        assert_eq!(refuse("/elsewhere/.zshrc"), ReleaseRefusal::OutsideHome);
        assert_eq!(refuse("/h/.bashrc"), ReleaseRefusal::NotLinked);
        assert_eq!(
            refuse("/h/.config/nvim"),
            ReleaseRefusal::UsedBy(User::Step("nvim".into()))
        );
    }

    #[test]
    fn removes_only_that_entry() {
        let text = manifest_text();
        let m = Manifest::parse(&text).unwrap();
        for link in &m.links {
            let out = without_entry(&text, link).unwrap();
            let after = Manifest::parse(&out).unwrap();
            assert_eq!(after.links.len(), 2, "{out}");
            assert!(!after.links.contains(link), "{out}");
            assert_eq!(after.steps.len(), 1, "{out}");
            assert!(out.starts_with(STARTER.lines().next().unwrap()), "{out}");
            assert!(out.contains("# setup\n[[step]]"), "{out}");
            assert!(!out.contains("\n\n\n"), "{out}");
        }
        let gone = Link {
            source: "x".into(),
            target: "x".into(),
        };
        assert_eq!(without_entry(&text, &gone), None);
    }

    #[test]
    fn removes_several_entries_or_refuses() {
        let text = manifest_text();
        let m = Manifest::parse(&text).unwrap();
        let out = without_entries(&text, &m.links[..2]).unwrap();
        assert_eq!(Manifest::parse(&out).unwrap().links.len(), 1, "{out}");
        let gone = Link {
            source: "x".into(),
            target: "x".into(),
        };
        assert_eq!(
            without_entries(&text, &[gone]),
            Err(EditError::NotFound("x".into()))
        );
    }
}
