//! Real changes run only on the live checkout.

use dotfiles_core::place::Place;

use crate::error::Error;
use crate::system::git::Git;

/// Refuses `what` on a development copy of the real home.
///
/// # Errors
/// [`Error::NotLiveCheckout`], with what the user needs to set it up.
pub fn require(place: &Place, git: &Git, what: &'static str) -> Result<(), Error> {
    if !place.is_development_copy() {
        return Ok(());
    }
    Err(Error::NotLiveCheckout {
        what,
        live: place.live_dir(),
        repo: place.repo.clone(),
        url: git.remote_url(),
    })
}
