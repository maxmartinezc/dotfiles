//! Moving a file or folder between home and the repository, and reading what
//! it holds before that.

use std::fs;
use std::path::Path;

/// One file inside what is being added: its path relative to the added path
/// (empty for a single file), and its bytes when readable.
pub struct Entry {
    /// The path relative to the added path; empty when the added path is a file.
    pub rel: String,
    /// The contents, or `None` when unreadable.
    pub bytes: Option<Vec<u8>>,
}

/// Every file at or under `path`, without following links.
#[must_use]
pub fn walk(path: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    collect(path, "", true, &mut out);
    out
}

/// The paths of every file at or under `path`, relative to it, without
/// reading them or following links.
#[must_use]
pub fn names(path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    collect(path, "", false, &mut out);
    out.into_iter().map(|e| e.rel).collect()
}

fn collect(path: &Path, rel: &str, read: bool, out: &mut Vec<Entry>) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if !meta.is_dir() {
        out.push(Entry {
            rel: rel.to_string(),
            bytes: (read && meta.is_file())
                .then(|| fs::read(path).ok())
                .flatten(),
        });
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let child = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        collect(&path.join(&name), &child, read, out);
    }
}

/// Creates the folders above `path`.
///
/// # Errors
/// The file system's message.
pub fn make_parent(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(parent) => fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display())),
        None => Ok(()),
    }
}

/// Moves `from` to `to`, creating `to`'s parent folders.
///
/// # Errors
/// The file system's message.
pub fn move_to(from: &Path, to: &Path) -> Result<(), String> {
    make_parent(to)?;
    fs::rename(from, to)
        .map_err(|e| format!("cannot move {} to {}: {e}", from.display(), to.display()))
}

/// Removes `dir` and the folders in it when they hold no files; true when
/// `dir` is gone.
pub fn remove_empty(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut empty = true;
    for e in entries.flatten() {
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if !(is_dir && remove_empty(&e.path())) {
            empty = false;
        }
    }
    empty && fs::remove_dir(dir).is_ok()
}

/// Whether the files at `a` and `b` hold the same bytes (folders: the same
/// files with the same bytes).
#[must_use]
pub fn same_content(left: &Path, right: &Path) -> bool {
    let rels = names(left);
    rels == names(right)
        && rels.iter().all(|rel| {
            let (one, other) = (left.join(rel), right.join(rel));
            let len = |p: &Path| fs::symlink_metadata(p).ok().map(|m| m.len());
            len(&one).is_some()
                && len(&one) == len(&other)
                && matches!((fs::read(&one), fs::read(&other)), (Ok(x), Ok(y)) if x == y)
        })
}

/// Removes the empty folders above `path`, up to (not including) `stop`.
pub fn remove_empty_parents(path: &Path, stop: &Path) {
    let mut dir = path.parent();
    while let Some(d) = dir.filter(|d| d.starts_with(stop) && *d != stop) {
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_and_moves() -> std::io::Result<()> {
        let t = tempfile::tempdir()?;
        let dir = t.path().join("nvim");
        fs::create_dir_all(dir.join("lua"))?;
        fs::write(dir.join("init.lua"), "a")?;
        fs::write(dir.join("lua/x.lua"), "b")?;
        let rels: Vec<String> = walk(&dir).into_iter().map(|e| e.rel).collect();
        assert_eq!(rels, vec!["init.lua", "lua/x.lua"]);
        move_to(&dir, &t.path().join("repo/.config/nvim")).map_err(std::io::Error::other)?;
        assert!(t.path().join("repo/.config/nvim/lua/x.lua").is_file());
        move_to(&t.path().join("repo/.config/nvim"), &dir).map_err(std::io::Error::other)?;
        remove_empty_parents(&t.path().join("repo/.config/nvim"), &t.path().join("repo"));
        assert!(!t.path().join("repo/.config").exists() && t.path().join("repo").is_dir());
        Ok(())
    }

    #[test]
    fn lists_names_and_compares_contents() -> std::io::Result<()> {
        let t = tempfile::tempdir()?;
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        for dir in [&a, &b] {
            fs::create_dir_all(dir.join("sub"))?;
            fs::write(dir.join("x"), "1")?;
            fs::write(dir.join("sub/y"), "2")?;
        }
        assert_eq!(names(&a), vec!["sub/y", "x"]);
        assert!(same_content(&a, &b));
        fs::write(b.join("sub/y"), "3")?;
        assert!(!same_content(&a, &b));
        fs::write(b.join("sub/y"), "2")?;
        fs::write(b.join("z"), "")?;
        assert!(!same_content(&a, &b));
        Ok(())
    }
}
