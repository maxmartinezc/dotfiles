//! Running external commands, and the `git -C <dir>` calls the commands share.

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

/// Runs git in `dir`; the trimmed stdout, or `None` on failure.
pub fn git_line(dir: &Path, args: &[&str]) -> Option<String> {
    git(dir, args).ok().map(|s| s.trim().to_string())
}

/// True when `name` resolves to a commit in `dir`.
pub fn has_ref(dir: &Path, name: &str) -> bool {
    git(dir, &["rev-parse", "--verify", "--quiet", name]).is_ok()
}

/// The number of commits in `range`.
pub fn count(dir: &Path, range: &str) -> Option<u64> {
    git_line(dir, &["rev-list", "--count", range]).and_then(|s| s.parse().ok())
}

/// The URL of `origin`.
pub fn remote_url(dir: &Path) -> Option<String> {
    git_line(dir, &["remote", "get-url", "origin"])
}

/// The remote's default branch, such as `origin/main`, when `origin/HEAD` is set.
pub fn origin_head(dir: &Path) -> Option<String> {
    git_line(
        dir,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    )
}
