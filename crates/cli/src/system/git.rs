//! A Git working tree, through the `git` command.

use std::cell::OnceCell;
use std::fs;
use std::path::{Path, PathBuf};

use super::process::git;

/// The working tree at a folder.
pub struct Git {
    repo: PathBuf,
    /// The remote's default branch once read: `fetch` does not change it.
    default: OnceCell<String>,
}

impl Git {
    /// The working tree at `repo`.
    #[must_use]
    pub fn new(repo: &Path) -> Self {
        Self {
            repo: repo.to_path_buf(),
            default: OnceCell::new(),
        }
    }

    /// Runs git here; stdout, or Git's message.
    fn run(&self, args: &[&str]) -> Result<String, String> {
        git(&self.repo, args)
    }

    /// Runs git here with `paths` after `--`.
    fn run_on<S: AsRef<str>>(&self, args: &[&str], paths: &[S]) -> Result<String, String> {
        let mut all = args.to_vec();
        all.push("--");
        all.extend(paths.iter().map(AsRef::as_ref));
        self.run(&all)
    }

    /// The trimmed stdout, or `None` on failure.
    fn line(&self, args: &[&str]) -> Option<String> {
        self.run(args).ok().map(|s| s.trim().to_string())
    }

    /// Each line of stdout; none on failure.
    fn lines(output: Result<String, String>) -> Vec<String> {
        output
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Clones `url` into `dest`.
    ///
    /// # Errors
    /// Git's message.
    pub fn clone_into(url: &str, dest: &Path) -> Result<(), String> {
        let parent = dest.parent().unwrap_or(Path::new("/"));
        git(parent, &["clone", "--quiet", url, &dest.to_string_lossy()]).map(|_| ())
    }

    /// True when the folder is a Git working tree.
    #[must_use]
    pub fn is_repo(&self) -> bool {
        self.run(&["rev-parse", "--git-dir"]).is_ok()
    }

    /// The current branch, or `None` when detached.
    #[must_use]
    pub fn branch(&self) -> Option<String> {
        self.line(&["symbolic-ref", "--quiet", "--short", "HEAD"])
    }

    /// The remote's default branch name, or `master`/`main` locally.
    #[must_use]
    pub fn default_branch(&self) -> String {
        if let Some(name) = self.default.get() {
            return name.clone();
        }
        let head = self.line(&[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ]);
        if let Some(r) = head {
            let name = r.strip_prefix("origin/").unwrap_or(&r).to_string();
            return self.default.get_or_init(|| name).clone();
        }
        ["master", "main"]
            .into_iter()
            .find(|b| self.has_branch(b))
            .unwrap_or("master")
            .to_string()
    }

    /// True when a local branch `name` exists.
    #[must_use]
    pub fn has_branch(&self, name: &str) -> bool {
        self.has_ref(&format!("refs/heads/{name}"))
    }

    /// Stages `paths` and commits them with `message`.
    ///
    /// # Errors
    /// Git's message, such as a missing name and email.
    pub fn commit(&self, paths: &[&str], message: &str) -> Result<(), String> {
        self.run_on(&["add"], paths)?;
        self.run_on(&["commit", "--quiet", "-m", message], paths)
            .map(|_| ())
    }

    /// Which of `paths` (relative to the repository; they need not exist)
    /// `.gitignore` leaves out. On any doubt, none: they are then screened.
    #[must_use]
    pub fn ignored(&self, paths: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        for chunk in paths.chunks(200) {
            out.extend(Self::lines(self.run_on(&["check-ignore"], chunk)));
        }
        out
    }

    /// Stages every change and commits it with `message`.
    ///
    /// # Errors
    /// Git's message.
    pub fn commit_all(&self, message: &str) -> Result<(), String> {
        self.run(&["add", "--all"])?;
        self.run(&["commit", "--quiet", "-m", message]).map(|_| ())
    }

    /// Unstages `paths`, after a commit that did not happen.
    pub fn unstage(&self, paths: &[&str]) {
        let _ = self.run_on(&["reset", "--quiet"], paths);
    }

    /// One line per commit in `range` (or everything reachable from `range`),
    /// newest first: short hash and subject.
    #[must_use]
    pub fn log(&self, range: &str) -> Vec<String> {
        Self::lines(self.run(&["log", "--format=%h %s", range]))
    }

    /// Pushes HEAD to `branch` on `origin`, and tracks it.
    ///
    /// # Errors
    /// Git's message.
    pub fn push(&self, branch: &str) -> Result<(), String> {
        let spec = format!("HEAD:refs/heads/{branch}");
        self.run(&["push", "--quiet", "--set-upstream", "origin", &spec])
            .map(|_| ())
    }

    /// The commit at HEAD.
    #[must_use]
    pub fn head(&self) -> Option<String> {
        self.line(&["rev-parse", "--verify", "--quiet", "HEAD"])
    }

    /// The URL of `origin`.
    #[must_use]
    pub fn remote_url(&self) -> Option<String> {
        self.line(&["remote", "get-url", "origin"])
    }

    /// Files under `paths` changed between `since` and HEAD; `None` when Git
    /// cannot tell.
    #[must_use]
    pub fn changed_since(&self, since: &str, paths: &[String]) -> Option<Vec<String>> {
        let out = self.run_on(&["diff", "--name-only", since, "HEAD"], paths);
        out.is_ok().then(|| Self::lines(out))
    }

    /// Everything pending, for the watcher's fingerprint: status, diff,
    /// untracked files and their contents, and HEAD.
    #[must_use]
    pub fn pending_state(&self) -> Vec<u8> {
        let mut state = Vec::new();
        for args in [
            &["status", "--porcelain=v1", "--untracked-files=all"][..],
            &["diff", "HEAD"],
            &["rev-parse", "HEAD"],
        ] {
            state.extend(self.run(args).unwrap_or_default().into_bytes());
        }
        for f in Self::lines(self.run(&["ls-files", "--others", "--exclude-standard"])) {
            state.extend(f.as_bytes());
            state.extend(fs::read(self.repo.join(&f)).unwrap_or_default());
        }
        state
    }

    /// Tracked and untracked (not ignored) files, relative to the repository.
    #[must_use]
    pub fn files(&self) -> Option<Vec<String>> {
        let out = self
            .run(&["ls-files", "--cached", "--others", "--exclude-standard"])
            .ok()?;
        Some(
            out.lines()
                .filter(|p| self.repo.join(p).is_file())
                .map(str::to_string)
                .collect(),
        )
    }

    /// Fetches `origin`.
    ///
    /// # Errors
    /// Git's message.
    pub fn fetch(&self) -> Result<(), String> {
        self.run(&["fetch", "--quiet", "origin"]).map(|_| ())
    }

    /// True when `name` resolves to a commit.
    #[must_use]
    pub fn has_ref(&self, name: &str) -> bool {
        self.run(&["rev-parse", "--verify", "--quiet", name])
            .is_ok()
    }

    /// Fast-forwards to `upstream`; false when it cannot.
    #[must_use]
    pub fn fast_forward(&self, upstream: &str) -> bool {
        self.run(&["merge", "--quiet", "--ff-only", upstream])
            .is_ok()
    }

    /// Merges `upstream`; false on a conflict.
    #[must_use]
    pub fn merge(&self, upstream: &str) -> bool {
        self.run(&["merge", "--quiet", "--no-edit", upstream])
            .is_ok()
    }

    /// Aborts a merge in progress.
    pub fn abort_merge(&self) {
        let _ = self.run(&["merge", "--abort"]);
    }
}

mod changes;
#[cfg(test)]
mod tests;
