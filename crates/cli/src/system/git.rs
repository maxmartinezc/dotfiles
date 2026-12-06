//! A Git working tree, through the `git` command.

use std::fs;
use std::path::{Path, PathBuf};

use dotfiles_core::changes::Change;
use dotfiles_core::watcher::Unpushed;

use super::process::{self, git, git_line};

/// The working tree at a folder.
pub struct Git {
    repo: PathBuf,
}

impl Git {
    /// The working tree at `repo`.
    #[must_use]
    pub fn new(repo: &Path) -> Self {
        Self {
            repo: repo.to_path_buf(),
        }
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
        git(&self.repo, &["rev-parse", "--git-dir"]).is_ok()
    }

    /// The current branch, or `None` when detached.
    #[must_use]
    pub fn branch(&self) -> Option<String> {
        git_line(&self.repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])
    }

    /// `git status --porcelain` lines.
    #[must_use]
    pub fn dirty(&self) -> Vec<String> {
        git(&self.repo, &["status", "--porcelain"])
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Each uncommitted change, read with `-z` so paths are never quoted.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        let args = ["status", "--porcelain", "-z", "--untracked-files=all"];
        let out = git(&self.repo, &args).unwrap_or_default();
        let mut fields = out.split('\0').filter(|f| !f.is_empty());
        let mut list = Vec::new();
        while let Some(entry) = fields.next() {
            let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
                continue;
            };
            if code.contains('R') || code.contains('C') {
                // The next field is the old name.
                fields.next();
            }
            list.push(Change::new(code, path));
        }
        list
    }

    /// Shows `git diff` for `paths` (all when empty) on the terminal.
    ///
    /// # Errors
    /// Git's failure.
    pub fn show_diff(&self, paths: &[String]) -> Result<(), String> {
        let mut args = vec!["diff", "--"];
        args.extend(paths.iter().map(String::as_str));
        process::git_attached(&self.repo, &args)
    }

    /// The remote's default branch name, or `master`/`main` locally.
    #[must_use]
    pub fn default_branch(&self) -> String {
        if let Some(r) = process::origin_head(&self.repo) {
            return r.strip_prefix("origin/").unwrap_or(&r).to_string();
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
        let mut add = vec!["add", "--"];
        add.extend(paths);
        git(&self.repo, &add)?;
        let mut commit = vec!["commit", "--quiet", "-m", message, "--"];
        commit.extend(paths);
        git(&self.repo, &commit).map(|_| ())
    }

    /// Which of `paths` (relative to the repository; they need not exist)
    /// `.gitignore` leaves out. On any doubt, none: they are then screened.
    #[must_use]
    pub fn ignored(&self, paths: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        for chunk in paths.chunks(200) {
            let mut args = vec!["check-ignore", "--"];
            args.extend(chunk.iter().map(String::as_str));
            if let Ok(found) = git(&self.repo, &args) {
                out.extend(found.lines().map(str::to_string));
            }
        }
        out
    }

    /// Stages every change and commits it with `message`.
    ///
    /// # Errors
    /// Git's message.
    pub fn commit_all(&self, message: &str) -> Result<(), String> {
        git(&self.repo, &["add", "--all"])?;
        git(&self.repo, &["commit", "--quiet", "-m", message]).map(|_| ())
    }

    /// Unstages `paths`, after a commit that did not happen.
    pub fn unstage(&self, paths: &[&str]) {
        let mut args = vec!["reset", "--quiet", "--"];
        args.extend(paths);
        let _ = git(&self.repo, &args);
    }

    /// One line per commit in `range` (or everything reachable from `range`),
    /// newest first: short hash and subject.
    #[must_use]
    pub fn log(&self, range: &str) -> Vec<String> {
        git(&self.repo, &["log", "--format=%h %s", range])
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Pushes HEAD to `branch` on `origin`, and tracks it.
    ///
    /// # Errors
    /// Git's message.
    pub fn push(&self, branch: &str) -> Result<(), String> {
        let spec = format!("HEAD:refs/heads/{branch}");
        git(
            &self.repo,
            &["push", "--quiet", "--set-upstream", "origin", &spec],
        )
        .map(|_| ())
    }

    /// The commit at HEAD.
    #[must_use]
    pub fn head(&self) -> Option<String> {
        git_line(&self.repo, &["rev-parse", "--verify", "--quiet", "HEAD"])
    }

    /// The URL of `origin`.
    #[must_use]
    pub fn remote_url(&self) -> Option<String> {
        process::remote_url(&self.repo)
    }

    /// Files under `paths` changed between `since` and HEAD; `None` when Git
    /// cannot tell.
    #[must_use]
    pub fn changed_since(&self, since: &str, paths: &[String]) -> Option<Vec<String>> {
        let mut args = vec!["diff", "--name-only", since, "HEAD", "--"];
        args.extend(paths.iter().map(String::as_str));
        git(&self.repo, &args)
            .ok()
            .map(|s| s.lines().map(str::to_string).collect())
    }

    /// Unpushed commits; `Commits(0)` when there is no remote.
    #[must_use]
    pub fn unpushed(&self) -> Unpushed {
        if self.has_ref("@{u}") {
            return Unpushed::Commits(self.count("@{u}..HEAD"));
        }
        let has_remote = git_line(&self.repo, &["remote"]).is_some_and(|r| !r.is_empty());
        if !has_remote || !self.has_ref("HEAD") {
            return Unpushed::Commits(0);
        }
        // No upstream: count commits beyond the remote's default branch.
        let base = process::origin_head(&self.repo).or_else(|| {
            ["origin/master", "origin/main"]
                .into_iter()
                .find(|c| self.has_ref(c))
                .map(String::from)
        });
        match base {
            Some(b) => Unpushed::Commits(self.count(&format!("{b}..HEAD"))),
            None => Unpushed::NotPushed,
        }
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
            state.extend(git(&self.repo, args).unwrap_or_default().into_bytes());
        }
        let untracked =
            git(&self.repo, &["ls-files", "--others", "--exclude-standard"]).unwrap_or_default();
        for f in untracked.lines() {
            state.extend(f.as_bytes());
            state.extend(fs::read(self.repo.join(f)).unwrap_or_default());
        }
        state
    }

    /// Tracked and untracked (not ignored) files, relative to the repository.
    #[must_use]
    pub fn files(&self) -> Option<Vec<String>> {
        let out = git(
            &self.repo,
            &["ls-files", "--cached", "--others", "--exclude-standard"],
        )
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
        git(&self.repo, &["fetch", "--quiet", "origin"]).map(|_| ())
    }

    /// True when `name` resolves to a commit.
    #[must_use]
    pub fn has_ref(&self, name: &str) -> bool {
        process::has_ref(&self.repo, name)
    }

    /// Commits on `upstream` that HEAD lacks.
    #[must_use]
    pub fn behind(&self, upstream: &str) -> Option<u64> {
        process::count(&self.repo, &format!("HEAD..{upstream}"))
    }

    /// Fast-forwards to `upstream`; false when it cannot.
    #[must_use]
    pub fn fast_forward(&self, upstream: &str) -> bool {
        git(&self.repo, &["merge", "--quiet", "--ff-only", upstream]).is_ok()
    }

    /// Merges `upstream`; false on a conflict.
    #[must_use]
    pub fn merge(&self, upstream: &str) -> bool {
        git(&self.repo, &["merge", "--quiet", "--no-edit", upstream]).is_ok()
    }

    /// Aborts a merge in progress.
    pub fn abort_merge(&self) {
        let _ = git(&self.repo, &["merge", "--abort"]);
    }

    fn count(&self, range: &str) -> u64 {
        process::count(&self.repo, range).unwrap_or(0)
    }
}
#[cfg(test)]
mod tests;
