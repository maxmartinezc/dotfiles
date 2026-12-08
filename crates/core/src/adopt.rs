//! `link PATH`: where a file from the home folder goes in the repository, and
//! what keeps it out.

use std::path::{Path, PathBuf};

use crate::audit::Finding;
use crate::manifest::{Link, Manifest};
use crate::paths::{PathError, at_or_inside, validate_relative};

/// A file or folder to adopt: its place under home and in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adoption {
    /// The path under home, such as `.config/nvim`.
    pub target: String,
    /// The path in the repository; the same as `target` unless chosen.
    pub source: String,
    /// The entries inside the folder that it takes in, each already at its
    /// place below `source`: linking the folder replaces them, which keeps
    /// files that apps save by replacing them (a link to one file does not
    /// survive that).
    pub absorbs: Vec<Link>,
}

/// Why a path cannot be linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// It is not inside the home folder.
    OutsideHome,
    /// It is the live checkout, or inside it.
    InsideCheckout,
    /// It is not there.
    Missing,
    /// It is a symbolic link (perhaps already managed).
    IsLink,
    /// It holds a Git repository of its own.
    HasGitRepository,
    /// The manifest already links this target.
    AlreadyLinked,
    /// The manifest links a path inside it from another place in the
    /// repository, so the folder cannot take it in.
    KeptElsewhere(Link),
    /// The repository already has this path.
    SourceTaken(String),
    /// The chosen repository path is not acceptable.
    BadPath(PathError),
    /// `.gitignore` leaves out everything in it, so nothing would be committed.
    AllIgnored,
    /// `--as` names one place, but several paths were given.
    AsWithSeveral,
    /// The audit found something that must never be tracked.
    Unsafe(Vec<Finding>),
}

/// Plans adopting the absolute `path`. `home` and `live` are the home folder
/// and the live checkout; `chosen` is `--as`.
///
/// # Errors
/// A [`Refusal`] when the path cannot be added.
pub fn plan(
    path: &Path,
    home: &Path,
    live: &Path,
    chosen: Option<&str>,
    m: &Manifest,
) -> Result<Adoption, Refusal> {
    if path.starts_with(live) {
        return Err(Refusal::InsideCheckout);
    }
    let target = path
        .strip_prefix(home)
        .ok()
        .filter(|rel| !rel.as_os_str().is_empty())
        .ok_or(Refusal::OutsideHome)?
        .to_string_lossy()
        .into_owned();
    let source = chosen.map_or_else(|| target.clone(), str::to_string);
    validate_relative(&source).map_err(Refusal::BadPath)?;
    if m.links.iter().any(|l| l.target == target) {
        return Err(Refusal::AlreadyLinked);
    }
    let absorbs = absorbed(&target, &source, m)?;
    if m.links
        .iter()
        .filter(|l| !absorbs.contains(l))
        .any(|l| at_or_inside(&l.source, &source) || at_or_inside(&source, &l.source))
    {
        return Err(Refusal::SourceTaken(source));
    }
    Ok(Adoption {
        target,
        source,
        absorbs,
    })
}

/// Whether the repository paths `files`, already in the folder a link would
/// move in, all belong to the entries it takes in, so nothing else is lost.
#[must_use]
pub fn only_absorbed(files: &[String], absorbs: &[Link]) -> bool {
    files
        .iter()
        .all(|f| absorbs.iter().any(|l| at_or_inside(&l.source, f)))
}

/// The entries inside the folder `target`, each of which must sit at the same
/// path below `source` in the repository.
fn absorbed(target: &str, source: &str, m: &Manifest) -> Result<Vec<Link>, Refusal> {
    let prefix = format!("{target}/");
    m.links
        .iter()
        .filter_map(|l| l.target.strip_prefix(&prefix).map(|rel| (l, rel)))
        .map(|(l, rel)| {
            if l.source == format!("{source}/{rel}") {
                Ok(l.clone())
            } else {
                Err(Refusal::KeptElsewhere(l.clone()))
            }
        })
        .collect()
}

/// The commit message for these adoptions.
#[must_use]
pub fn commit_message(added: &[Adoption]) -> String {
    let names: Vec<&str> = added.iter().map(|a| a.target.as_str()).collect();
    format!("Link {}", names.join(", "))
}

/// Normalises a path: removes `.` parts and resolves `..` against earlier parts.
#[must_use]
pub fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        Manifest::parse("[[link]]\nsource = \"shell\"\ntarget = \".shell\"\n").unwrap()
    }

    #[test]
    fn keeps_the_home_path_unless_chosen() {
        let (home, live) = (Path::new("/h"), Path::new("/h/.dotfiles"));
        let m = manifest();
        let a = plan(Path::new("/h/.config/nvim"), home, live, None, &m).unwrap();
        assert_eq!(
            a,
            Adoption {
                target: ".config/nvim".into(),
                source: ".config/nvim".into(),
                absorbs: Vec::new(),
            }
        );
        let b = plan(Path::new("/h/.zshrc"), home, live, Some("zsh/zshrc"), &m).unwrap();
        assert_eq!(b.source, "zsh/zshrc");
        assert_eq!(commit_message(&[a, b]), "Link .config/nvim, .zshrc");
    }

    #[test]
    fn a_folder_takes_in_the_links_inside_it() {
        let (home, live) = (Path::new("/h"), Path::new("/h/.dotfiles"));
        let m = Manifest::parse(
            "[[link]]\nsource = \".app/prefs.json\"\ntarget = \".app/prefs.json\"\n\
             [[link]]\nsource = \"other/x\"\ntarget = \".other/x\"\n",
        )
        .unwrap();
        let a = plan(Path::new("/h/.app"), home, live, None, &m).unwrap();
        assert_eq!(a.absorbs, vec![m.links[0].clone()]);
        assert_eq!(a.source, ".app");
        // Inside the folder, but kept elsewhere in the repository: refused.
        let elsewhere = plan(Path::new("/h/.other"), home, live, None, &m).unwrap_err();
        assert_eq!(elsewhere, Refusal::KeptElsewhere(m.links[1].clone()));
        // A folder inside a linked one is still refused.
        let m2 = manifest();
        let inner = plan(Path::new("/h/x"), home, live, Some("shell/x"), &m2).unwrap_err();
        assert_eq!(inner, Refusal::SourceTaken("shell/x".into()));
    }

    #[test]
    fn a_folder_already_in_the_repository_holds_only_what_it_takes_in() {
        let m = Manifest::parse("[[link]]\nsource = \".app/a\"\ntarget = \".app/a\"\n").unwrap();
        let files = |list: &[&str]| list.iter().map(|f| (*f).to_string()).collect::<Vec<_>>();
        assert!(only_absorbed(&files(&[".app/a"]), &m.links));
        assert!(!only_absorbed(&files(&[".app/a", ".app/b"]), &m.links));
    }

    #[test]
    fn refuses_what_cannot_be_added() {
        let (home, live) = (Path::new("/h"), Path::new("/h/.dotfiles"));
        let m = manifest();
        let refuse = |p: &str, chosen| plan(Path::new(p), home, live, chosen, &m).unwrap_err();
        assert_eq!(refuse("/elsewhere/x", None), Refusal::OutsideHome);
        assert_eq!(refuse("/h", None), Refusal::OutsideHome);
        assert_eq!(refuse("/h/.dotfiles/x", None), Refusal::InsideCheckout);
        assert_eq!(refuse("/h/.shell", None), Refusal::AlreadyLinked);
        assert_eq!(
            refuse("/h/x", Some("shell/x")),
            Refusal::SourceTaken("shell/x".into())
        );
        assert!(matches!(refuse("/h/x", Some("../x")), Refusal::BadPath(_)));
    }

    #[test]
    fn normalises_dots() {
        assert_eq!(
            normalise(Path::new("/h/a/../.zshrc")),
            PathBuf::from("/h/.zshrc")
        );
        assert_eq!(normalise(Path::new("/h/./a")), PathBuf::from("/h/a"));
    }
}
