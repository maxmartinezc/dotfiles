//! launchd through `launchctl` in the user's GUI domain, or not at all on an
//! alternate home.

use std::cell::OnceCell;
use std::path::Path;

use super::Launchd;
use crate::system::process::run;

/// The real launchd.
#[derive(Debug, Default)]
pub struct Launchctl {
    domain: OnceCell<String>,
}

impl Launchctl {
    /// The user's GUI domain, such as `gui/501`; asked once.
    fn domain(&self) -> &str {
        self.domain.get_or_init(|| {
            let uid = run("id", &["-u"]).unwrap_or_default();
            format!("gui/{}", uid.trim())
        })
    }
}

impl Launchd for Launchctl {
    fn loaded(&self, label: &str) -> Option<bool> {
        Some(
            run(
                "launchctl",
                &["print", &format!("{}/{label}", self.domain())],
            )
            .is_ok(),
        )
    }

    fn load(&self, _label: &str, plist: &Path) -> Result<bool, String> {
        run(
            "launchctl",
            &["bootstrap", self.domain(), &plist.to_string_lossy()],
        )?;
        Ok(true)
    }

    fn unload(&self, label: &str) {
        let _ = run(
            "launchctl",
            &["bootout", &format!("{}/{label}", self.domain())],
        );
    }
}

/// An alternate home: plists are written, but launchd is never asked.
#[derive(Debug, Default)]
pub struct Unmanaged;

impl Launchd for Unmanaged {
    fn loaded(&self, _label: &str) -> Option<bool> {
        None
    }
    fn load(&self, _label: &str, _plist: &Path) -> Result<bool, String> {
        Ok(false)
    }
    fn unload(&self, _label: &str) {}
}
