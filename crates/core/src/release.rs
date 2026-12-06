//! `unlink`: which `[[link]]` entry a home path belongs to, what in the
//! manifest still uses its source, and the manifest text without the entry.

use std::path::Path;

use crate::manifest::{Link, Manifest, StepKind};
use crate::paths::Anchored;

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
    UsedBy(String),
}

/// Finds the entry linking the absolute `path` under `home`.
///
/// # Errors
/// A [`ReleaseRefusal`] when the path is not unlinkable.
pub fn plan(path: &Path, home: &Path, m: &Manifest) -> Result<Link, ReleaseRefusal> {
    let target = path
        .strip_prefix(home)
        .ok()
        .filter(|rel| !rel.as_os_str().is_empty())
        .ok_or(ReleaseRefusal::OutsideHome)?
        .to_string_lossy()
        .into_owned();
    let link = m
        .links
        .iter()
        .find(|l| l.target == target)
        .ok_or(ReleaseRefusal::NotLinked)?;
    let inside = |p: &str| p == link.source || p.starts_with(&format!("{}/", link.source));
    if let Some(user) = users(m).into_iter().find(|(_, p)| inside(p)) {
        return Err(ReleaseRefusal::UsedBy(user.0));
    }
    Ok(link.clone())
}

/// Every repository path the manifest uses besides its links, with what uses it.
fn users(m: &Manifest) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for step in &m.steps {
        let what = format!("the step '{}'", step.name);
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
    out.extend(rules.map(|p| ("the [check] rules".to_string(), p.clone())));
    for limit in &check.limits {
        out.extend(
            limit
                .files
                .iter()
                .map(|p| ("a [[check.limit]]".to_string(), p.clone())),
        );
    }
    out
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
            ReleaseRefusal::UsedBy("the step 'nvim'".into())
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
}
