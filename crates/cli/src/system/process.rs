//! Running external commands, and `git -C <dir>`.

use std::path::Path;
use std::process::Command;

/// Runs `program`; stdout on success, the trimmed stderr on failure.
pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    output(Command::new(program).args(args), program)
}

fn output(cmd: &mut Command, program: &str) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Runs git in `dir` with the terminal attached (its pager and colours).
///
/// # Errors
/// When git cannot start or fails.
pub fn git_attached(dir: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("git {} failed", args.join(" ")))
    }
}

/// Runs git in `dir`; stdout on success, stderr on failure.
pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    output(Command::new("git").arg("-C").arg(dir).args(args), "git")
}
