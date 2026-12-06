//! `dotfiles check`: audit the repository. Changes nothing.

use dotfiles_core::audit;
use dotfiles_core::manifest::{Manifest, ManifestError};

use super::Ctx;
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::check as present;
use crate::system::{links, repo};

/// Audits the repository; exit 1 when it finds problems.
///
/// # Errors
/// [`Error::NotARepo`] when Git cannot list the files.
pub fn check(ctx: &Ctx<'_>, out: &mut Outcome) -> Result<(), Error> {
    out.append(present::report(&findings(ctx)?));
    Ok(())
}

/// The audit's findings, and how many files it read.
///
/// # Errors
/// [`Error::NotARepo`] when Git cannot list the files.
pub fn findings(ctx: &Ctx<'_>) -> Result<(Vec<audit::Finding>, usize), Error> {
    let r = &ctx.place.repo;
    let files = repo::files(r)?;
    let manifest = repo::manifest_text(r)
        .map_err(ManifestError::Syntax)
        .and_then(|text| Manifest::parse(&text));
    let found = audit::audit(manifest.as_ref(), &files, |s| links::exists(&r.join(s)));
    Ok((found, files.len()))
}
