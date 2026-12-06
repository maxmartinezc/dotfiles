//! `dotfiles unlink PATH...`: the reverse of `link`. Replace each link with
//! the file or folder it points to, remove its `[[link]]` entry, and commit.
//! Everything is checked before anything moves; a failure part way puts
//! everything back.

use std::fs;
use std::path::{Path, PathBuf};

use dotfiles_core::manifest::{FILE_NAME, Link, Manifest};
use dotfiles_core::release::{self, ReleaseRefusal};

use super::{Ctx, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::{adopt::to_push, release as present};
use crate::system::{files, links, repo};

/// Unlinks `paths` (absolute).
///
/// # Errors
/// [`Error::ReleaseRefused`] before any change, or [`Error::ReleaseFailed`]
/// after putting everything back.
pub fn unlink(ctx: &Ctx<'_>, paths: &[PathBuf], dry: bool, out: &mut Outcome) -> Result<(), Error> {
    if !dry {
        require_live(ctx, "unlink")?;
    }
    let (home, repo) = (&ctx.place.home, &ctx.place.repo);
    let manifest = repo::manifest(repo)?;
    let mut planned: Vec<Link> = Vec::new();
    for path in paths {
        let refused = |why| Error::ReleaseRefused {
            path: path.clone(),
            why,
        };
        let link = release::plan(path, home, &manifest).map_err(refused)?;
        if !points_to(path, &repo.join(&link.source)) {
            return Err(refused(ReleaseRefusal::NotItsLink(link.source)));
        }
        if !planned.contains(&link) {
            planned.push(link);
        }
    }
    if dry {
        out.append(present::would_unlink(&planned));
        return Ok(());
    }
    release_all(ctx, &planned, &manifest).map_err(Error::ReleaseFailed)?;
    out.append(present::unlinked(&planned));
    out.append(to_push(ctx.git().unpushed()));
    Ok(())
}

/// True when `path` is a link that resolves to `source`.
fn points_to(path: &Path, source: &Path) -> bool {
    path.is_symlink()
        && fs::canonicalize(path).ok() == fs::canonicalize(source).ok()
        && source.exists()
}

/// The manifest without `planned`'s entries, checked to still parse.
fn edited(text: &str, planned: &[Link], before: &Manifest) -> Result<String, String> {
    let mut out = text.to_string();
    for l in planned {
        out = release::without_entry(&out, l).ok_or_else(|| {
            format!(
                "no [[link]] entry for {} was found in {FILE_NAME}",
                l.target
            )
        })?;
    }
    match Manifest::parse(&out) {
        Ok(m) if m.links.len() + planned.len() == before.links.len() => Ok(out),
        _ => Err(format!(
            "{FILE_NAME} could not be edited safely; remove the entries by hand"
        )),
    }
}

/// Moves each source back over its link, writes the manifest, and commits;
/// puts everything back on failure.
fn release_all(ctx: &Ctx<'_>, planned: &[Link], manifest: &Manifest) -> Result<(), String> {
    let (repo, home) = (&ctx.place.repo, &ctx.place.home);
    let before = repo::manifest_text(repo)?;
    let text = edited(&before, planned, manifest)?;
    let mut paths: Vec<&str> = planned.iter().map(|l| l.source.as_str()).collect();
    paths.push(FILE_NAME);
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let result = (|| {
        for l in planned {
            let (target, source) = (home.join(&l.target), repo.join(&l.source));
            links::unlink(&target)?;
            done.push((target.clone(), source.clone()));
            files::move_to(&source, &target)?;
            files::remove_empty_parents(&source, repo);
        }
        repo::write_manifest(repo, &text)?;
        ctx.git().commit(&paths, &release::commit_message(planned))
    })();
    if let Err(e) = result {
        for (target, source) in done.iter().rev() {
            if !source.exists() {
                let _ = files::move_to(target, source);
            }
            let _ = links::link(source, target);
        }
        let _ = repo::write_manifest(repo, &before);
        ctx.git().unstage(&paths);
        return Err(e);
    }
    Ok(())
}
