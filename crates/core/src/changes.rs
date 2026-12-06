//! This Mac's changes not saved to the repository yet: what kind each is, how
//! to name the repository, where a path given on the command line lives in
//! it, and which changes that path covers.

use std::path::Path;

use crate::manifest::Manifest;

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// Its contents changed.
    Modified,
    /// It is not tracked yet.
    New,
    /// It is gone.
    Deleted,
    /// It was moved.
    Renamed,
}

/// One uncommitted change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What happened.
    pub kind: ChangeKind,
    /// The file, relative to the repository (a folder ends with `/`).
    pub path: String,
}

impl Change {
    /// A change from Git's two-letter status `code` (`" M"`, `"??"`, ...).
    #[must_use]
    pub fn new(code: &str, path: &str) -> Self {
        let kind = if code == "??" || code.contains('A') {
            ChangeKind::New
        } else if code.contains('D') {
            ChangeKind::Deleted
        } else if code.contains('R') {
            ChangeKind::Renamed
        } else {
            ChangeKind::Modified
        };
        Self {
            kind,
            path: path.to_string(),
        }
    }
}

/// How messages name the repository: `owner/name` from a hosted URL
/// (`https://host/owner/name.git`, `git@host:owner/name.git`), the folder's
/// name for a local path, or "the repository" when there is no remote.
#[must_use]
pub fn repo_name(url: Option<&str>) -> String {
    let Some(url) = url.map(str::trim).filter(|u| !u.is_empty()) else {
        return "the repository".into();
    };
    let (path, hosted) = if let Some((_, rest)) = url.split_once("://") {
        (rest.split_once('/').map_or("", |(_, p)| p), true)
    } else if let Some((_, rest)) = url.split_once(':').filter(|(h, _)| !h.contains('/')) {
        (rest, true)
    } else {
        (url, false)
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let keep = if hosted { 2 } else { 1 };
    let name = parts[parts.len().saturating_sub(keep)..].join("/");
    if name.is_empty() {
        url.to_string()
    } else {
        name
    }
}

/// The suggested commit message for `changes`: the paths, up to three.
#[must_use]
pub fn commit_message(changes: &[Change]) -> String {
    let names: Vec<&str> = changes.iter().take(3).map(|c| c.path.as_str()).collect();
    match changes.len() {
        0..=3 => format!("Update {}", names.join(", ")),
        n => format!("Update {} and {} more", names.join(", "), n - 3),
    }
}

/// Where the absolute `path` lives in the repository: a path inside the
/// repository as it is, or a linked path under home through its `[[link]]`.
/// The empty string stands for the whole repository; `None` when neither.
#[must_use]
pub fn repo_path(path: &Path, home: &Path, repo: &Path, m: &Manifest) -> Option<String> {
    if let Ok(rel) = path.strip_prefix(repo) {
        return Some(rel.to_string_lossy().into_owned());
    }
    let rel = path.strip_prefix(home).ok()?.to_string_lossy().into_owned();
    m.links.iter().find_map(|l| {
        if rel == l.target {
            Some(l.source.clone())
        } else {
            rel.strip_prefix(&format!("{}/", l.target))
                .map(|rest| format!("{}/{rest}", l.source))
        }
    })
}

/// True when `path` (relative to the repository) is within one of `scope`;
/// an empty scope, or an empty entry, covers everything.
#[must_use]
pub fn within(path: &str, scope: &[String]) -> bool {
    let path = path.trim_end_matches('/');
    let inside =
        |outer: &str, inner: &str| inner == outer || inner.starts_with(&format!("{outer}/"));
    scope.is_empty()
        || scope
            .iter()
            .any(|s| s.is_empty() || inside(s, path) || inside(path, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::link_entry;

    #[test]
    fn reads_git_codes() {
        let kind = |code| Change::new(code, "x").kind;
        assert_eq!(kind(" M"), ChangeKind::Modified);
        assert_eq!(kind("MM"), ChangeKind::Modified);
        assert_eq!(kind("??"), ChangeKind::New);
        assert_eq!(kind("A "), ChangeKind::New);
        assert_eq!(kind(" D"), ChangeKind::Deleted);
        assert_eq!(kind("R "), ChangeKind::Renamed);
    }

    #[test]
    fn names_the_repository() {
        let name = |u| repo_name(Some(u));
        assert_eq!(
            name("https://github.com/me/my-dotfiles.git"),
            "me/my-dotfiles"
        );
        assert_eq!(name("https://github.com/me/my-dotfiles"), "me/my-dotfiles");
        assert_eq!(name("git@github.com:me/my-dotfiles.git"), "me/my-dotfiles");
        assert_eq!(
            name("ssh://git@gitlab.example.com:22/team/me/dots.git"),
            "me/dots"
        );
        assert_eq!(name("/tmp/x/my-dotfiles.git"), "my-dotfiles");
        assert_eq!(name("/tmp/x/my-dotfiles/"), "my-dotfiles");
        assert_eq!(repo_name(None), "the repository");
    }

    #[test]
    fn suggests_a_message() {
        let some = |n: usize| -> Vec<Change> {
            (0..n)
                .map(|i| Change::new(" M", &format!("f{i}")))
                .collect()
        };
        assert_eq!(commit_message(&some(1)), "Update f0");
        assert_eq!(commit_message(&some(3)), "Update f0, f1, f2");
        assert_eq!(commit_message(&some(5)), "Update f0, f1, f2 and 2 more");
    }

    #[test]
    fn finds_paths_in_the_repository() {
        let text = format!(
            "{}{}",
            link_entry(".zshrc", ".zshrc"),
            link_entry("nvim", ".config/nvim")
        );
        let m = Manifest::parse(&text).unwrap();
        let (home, repo) = (Path::new("/h"), Path::new("/h/.dotfiles"));
        let find = |p: &str| repo_path(Path::new(p), home, repo, &m);
        assert_eq!(find("/h/.zshrc").as_deref(), Some(".zshrc"));
        assert_eq!(find("/h/.config/nvim").as_deref(), Some("nvim"));
        assert_eq!(
            find("/h/.config/nvim/lua/x.lua").as_deref(),
            Some("nvim/lua/x.lua")
        );
        assert_eq!(find("/h/.dotfiles/nvim").as_deref(), Some("nvim"));
        assert_eq!(find("/h/.dotfiles").as_deref(), Some(""));
        assert_eq!(find("/h/.bashrc"), None);
        assert_eq!(find("/h/.config/nvimx"), None);
        assert_eq!(find("/elsewhere"), None);
    }

    #[test]
    fn scopes_changes() {
        let scope = vec!["nvim".to_string()];
        assert!(within("nvim/init.lua", &scope));
        assert!(within("nvim", &scope));
        assert!(!within("nvimx", &scope));
        assert!(!within(".zshrc", &scope));
        // A whole new folder that holds the asked path.
        assert!(within("nvim/", &["nvim/lua/x.lua".to_string()]));
        assert!(within(".zshrc", &[]));
        assert!(within(".zshrc", &[String::new()]));
    }
}
