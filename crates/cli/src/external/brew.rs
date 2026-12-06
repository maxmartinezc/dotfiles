//! Homebrew bundles, through `brew bundle`.

use std::path::Path;
use std::process::{Command, Stdio};

use super::Homebrew;

/// Runs `brew bundle` without auto-updating Homebrew and never upgrading.
#[derive(Debug, Default)]
pub struct BrewCli;

fn brew(args: &[&str], brewfile: &Path, quiet: bool) -> bool {
    let mut cmd = Command::new("brew");
    cmd.args(args)
        .arg("--file")
        .arg(brewfile)
        .arg("--no-upgrade")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1");
    if quiet {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    cmd.status().is_ok_and(|s| s.success())
}

impl Homebrew for BrewCli {
    fn satisfied(&self, brewfile: &Path) -> bool {
        brew(&["bundle", "check"], brewfile, true)
    }
    fn install(&self, brewfile: &Path) -> bool {
        brew(&["bundle"], brewfile, false)
    }
}
