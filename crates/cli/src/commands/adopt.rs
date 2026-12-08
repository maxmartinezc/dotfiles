//! `dotfiles link PATH...`: move files from home into the repository, link
//! them back, add their `[[link]]` entries, and commit. Everything is checked
//! before anything moves; a failure part way puts everything back.

use std::path::{Path, PathBuf};

use dotfiles_core::adopt::{self, Adoption, Refusal};
use dotfiles_core::audit::{self, RepoFile};
use dotfiles_core::manifest::{FILE_NAME, Link, Manifest, link_entry};
use dotfiles_core::release::without_entry;

use super::absorb::{self, Inner, Kept};
use super::{Ctx, require_live};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::adopt as present;
use crate::system::{files, links, repo};

/// Links `paths` (absolute); `chosen` is `--as`.
///
/// # Errors
/// [`Error::AdoptRefused`] before any change, or [`Error::AdoptFailed`] after
/// putting everything back.
pub fn link(
    ctx: &Ctx<'_>,
    paths: &[PathBuf],
    chosen: Option<&str>,
    dry: bool,
    out: &mut Outcome,
) -> Result<(), Error> {
    if !dry {
        require_live(ctx, "link")?;
    }
    let manifest = repo::manifest(&ctx.place.repo)?;
    let mut previews: Vec<Preview> = Vec::new();
    for path in paths {
        let refused = |why| Error::AdoptRefused {
            path: path.clone(),
            why,
        };
        if chosen.is_some() && paths.len() > 1 {
            return Err(refused(Refusal::AsWithSeveral));
        }
        let p = check(ctx, path, chosen, &manifest).map_err(refused)?;
        let a = &p.adoption;
        if previews
            .iter()
            .any(|q| q.adoption.target == a.target || q.adoption.source == a.source)
        {
            return Err(refused(Refusal::SourceTaken(a.source.clone())));
        }
        previews.push(p);
    }
    if dry {
        out.append(present::would_link(&previews));
        return Ok(());
    }
    let planned: Vec<Adoption> = previews.iter().map(|p| p.adoption.clone()).collect();
    let kept = adopt_all(ctx, &planned).map_err(Error::AdoptFailed)?;
    out.append(present::added(&previews, &kept));
    out.append(present::to_save(&ctx.remote()));
    Ok(())
}

/// One path that can be linked, and what it will commit.
pub struct Preview {
    /// Where it goes.
    pub adoption: Adoption,
    /// True for a folder.
    pub is_folder: bool,
    /// The files it will commit, relative to it (empty for a single file).
    pub files: Vec<String>,
    /// How many files `.gitignore` leaves out.
    pub ignored: usize,
    /// The linked entries inside it that it takes in, and what is at each.
    pub absorbs: Vec<(Link, Inner)>,
}

/// Plans one path and checks the files it will commit.
fn check(
    ctx: &Ctx<'_>,
    path: &Path,
    chosen: Option<&str>,
    m: &Manifest,
) -> Result<Preview, Refusal> {
    let place = &ctx.place;
    let a = adopt::plan(path, &place.home, &place.repo, chosen, m)?;
    let is_folder = match std::fs::symlink_metadata(path) {
        Err(_) => return Err(Refusal::Missing),
        Ok(meta) if meta.file_type().is_symlink() => return Err(Refusal::IsLink),
        Ok(meta) => meta.is_dir(),
    };
    let in_repo = place.repo.join(&a.source);
    if links::exists(&in_repo) && !absorb::only_taken_in(&in_repo, &a.source, &a.absorbs) {
        return Err(Refusal::SourceTaken(a.source));
    }
    let absorbs = a
        .absorbs
        .iter()
        .map(|l| (l.clone(), absorb::inner(ctx, l)))
        .collect();
    let (kept, ignored) = committed(ctx, path, &a.source)?;
    let found = audit::screen(&kept);
    if !found.is_empty() {
        return Err(Refusal::Unsafe(found));
    }
    let prefix = format!("{}/", a.source);
    let files = if is_folder {
        kept.iter()
            .filter_map(|f| f.path.strip_prefix(&prefix).map(str::to_string))
            .collect()
    } else {
        Vec::new()
    };
    Ok(Preview {
        adoption: a,
        is_folder,
        files,
        ignored,
        absorbs,
    })
}

/// The files under `path` that would be committed at `source`, read for
/// screening, and how many `.gitignore` leaves out.
fn committed(ctx: &Ctx<'_>, path: &Path, source: &str) -> Result<(Vec<RepoFile>, usize), Refusal> {
    let entries = files::walk(path);
    if entries
        .iter()
        .any(|e| e.rel.split('/').any(|part| part == ".git"))
    {
        return Err(Refusal::HasGitRepository);
    }
    let in_repo = |rel: &str| {
        if rel.is_empty() {
            source.to_string()
        } else {
            format!("{source}/{rel}")
        }
    };
    let all: Vec<String> = entries.iter().map(|e| in_repo(&e.rel)).collect();
    let ignored = ctx.git().ignored(&all);
    let kept: Vec<RepoFile> = entries
        .into_iter()
        .map(|e| RepoFile {
            path: in_repo(&e.rel),
            text: e
                .bytes
                .filter(|b| !b.contains(&0))
                .and_then(|b| String::from_utf8(b).ok()),
        })
        .filter(|f| !ignored.contains(&f.path))
        .collect();
    if kept.is_empty() {
        return Err(Refusal::AllIgnored);
    }
    Ok((kept, ignored.len()))
}

/// Moves, links, writes the manifest, and commits; puts everything back on
/// failure. Returns the files kept over an older repository copy.
fn adopt_all(ctx: &Ctx<'_>, planned: &[Adoption]) -> Result<Vec<Kept>, String> {
    let (repo, home) = (&ctx.place.repo, &ctx.place.home);
    let before = repo::manifest_text(repo)?;
    let mut paths: Vec<&str> = planned.iter().map(|a| a.source.as_str()).collect();
    paths.push(FILE_NAME);
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut undo = Vec::new();
    let mut kept = Vec::new();
    let backups = ctx.backups();
    let result = (|| {
        let mut text = before.clone();
        for a in planned {
            let (target, source) = (home.join(&a.target), repo.join(&a.source));
            if !a.absorbs.is_empty() {
                kept.extend(absorb::take_in(
                    ctx, &a.absorbs, &source, &backups, &mut undo,
                )?);
                for l in &a.absorbs {
                    text = without_entry(&text, l)
                        .ok_or("an entry inside it is not in dotfiles.toml")?;
                }
            }
            files::move_to(&target, &source)?;
            done.push((target.clone(), source.clone()));
            links::link(&source, &target)?;
            text.push_str(&link_entry(&a.source, &a.target));
        }
        repo::write_manifest(repo, &text)?;
        ctx.git().commit(&paths, &adopt::commit_message(planned))
    })();
    if let Err(e) = result {
        for (target, source) in done.iter().rev() {
            let _ = links::unlink(target);
            let _ = files::move_to(source, target);
        }
        absorb::put_back(&undo);
        backups.tidy();
        let _ = repo::write_manifest(repo, &before);
        ctx.git().unstage(&paths);
        return Err(e);
    }
    Ok(kept)
}
