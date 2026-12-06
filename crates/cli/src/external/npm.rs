//! Global npm packages, through `npm`.

use std::process::{Command, Stdio};

use super::Npm;
use dotfiles_core::npm::installed_version;

/// Runs `npm`.
#[derive(Debug, Default)]
pub struct NpmCli;

impl Npm for NpmCli {
    fn installed(&self, package: &str) -> Option<String> {
        // npm exits nonzero when the package is absent, so read stdout either way.
        let out = Command::new("npm")
            .args(["list", "--global", package, "--depth=0"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        installed_version(&String::from_utf8_lossy(&out.stdout), package)
    }

    fn install(&self, package: &str, version: &str) -> bool {
        Command::new("npm")
            .args([
                "install",
                "--global",
                "--no-audit",
                "--no-fund",
                &format!("{package}@{version}"),
            ])
            .status()
            .is_ok_and(|s| s.success())
    }
}
