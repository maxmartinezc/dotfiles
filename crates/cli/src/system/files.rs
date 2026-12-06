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
    collect(path, "", &mut out);
    out
}

fn collect(path: &Path, rel: &str, out: &mut Vec<Entry>) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if !meta.is_dir() {
        out.push(Entry {
            rel: rel.to_string(),
            bytes: meta.is_file().then(|| fs::read(path).ok()).flatten(),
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
        collect(&path.join(&name), &child, out);
    }
}

/// Moves `from` to `to`, creating `to`'s parent folders.
///
/// # Errors
/// The file system's message.
pub fn move_to(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    fs::rename(from, to)
        .map_err(|e| format!("cannot move {} to {}: {e}", from.display(), to.display()))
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
}
