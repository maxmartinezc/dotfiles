//! `dotfiles init URL`: clone the live checkout, then set this Mac up from it.

use super::{Ctx, repair};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::pull as present;
use dotfiles_core::manifest::{FILE_NAME, STARTER};

use crate::system::{git::Git, links, repo};

/// What happened to `~/.dotfiles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveCheckout {
    /// Already a clone of the URL.
    AlreadyThere,
    /// A dry run would clone.
    WouldClone,
    /// Cloned now.
    Cloned,
}

/// Clones `url` into the live checkout (`ctx.place.repo`), starts a manifest
/// when the repository has none, then repairs; a dry run that would clone
/// stops there.
///
/// # Errors
/// [`Error::LiveTaken`], [`Error::CloneFailed`], [`Error::CommitFailed`] for
/// the starter manifest, or the repair's error.
pub fn init(
    ctx: &Ctx<'_>,
    url: &str,
    opts: &repair::Options,
    out: &mut Outcome,
) -> Result<(), Error> {
    let live = &ctx.place.repo;
    let checkout = if links::exists(live) {
        if Git::new(live).remote_url().as_deref() != Some(url) {
            return Err(Error::LiveTaken {
                live: live.clone(),
                url: url.into(),
            });
        }
        LiveCheckout::AlreadyThere
    } else if opts.dry_run {
        LiveCheckout::WouldClone
    } else {
        Git::clone_into(url, live).map_err(Error::CloneFailed)?;
        LiveCheckout::Cloned
    };
    out.append(present::cloned(checkout, url, live));
    if checkout == LiveCheckout::WouldClone {
        return Ok(());
    }
    if !live.join(FILE_NAME).exists() {
        repo::write_manifest(live, STARTER).map_err(Error::CommitFailed)?;
        Git::new(live)
            .commit(&[FILE_NAME], "Start dotfiles.toml")
            .map_err(Error::CommitFailed)?;
        out.append(present::started());
    }
    repair::repair(ctx, opts, out)
}
