//! Commands on PATH.

use std::env;
use std::os::unix::fs::PermissionsExt;

use super::Tools;

/// Looks commands up on the PATH of this process.
#[derive(Debug, Default)]
pub struct PathTools;

impl Tools for PathTools {
    fn found(&self, command: &str) -> bool {
        let Some(path) = env::var_os("PATH") else {
            return false;
        };
        env::split_paths(&path).any(|dir| {
            dir.join(command)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    }
}
