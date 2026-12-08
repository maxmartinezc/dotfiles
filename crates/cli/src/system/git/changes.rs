//! What differs between this Mac and the repository online.

use dotfiles_core::changes::Change;

use super::Git;
use crate::system::process;

/// Git's empty tree: the base when the repository online has nothing yet.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

impl Git {
    /// The default branch on `origin`, such as `origin/main`.
    #[must_use]
    pub fn upstream(&self) -> String {
        format!("origin/{}", self.default_branch())
    }

    /// The last version this Mac and the repository online agree on: their
    /// common commit, nothing at all when the repository online is empty, or
    /// this Mac's last recorded version when there is no repository online.
    fn base(&self) -> String {
        if let Some(common) = self.line(&["merge-base", "HEAD", &self.upstream()]) {
            return common;
        }
        if self.remote_url().is_some() || !self.has_ref("HEAD") {
            return EMPTY_TREE.to_string();
        }
        "HEAD".to_string()
    }

    /// Each file on this Mac that differs from that version: changed here,
    /// or recorded here by `link` or `unlink` but not saved online yet.
    #[must_use]
    pub fn unsaved(&self) -> Vec<Change> {
        self.unsaved_since(&self.base())
    }

    /// What [`Git::unsaved`] gives, and each file the repository online
    /// changed since that same version, read once.
    #[must_use]
    pub fn both_ways(&self) -> (Vec<Change>, Vec<Change>) {
        let base = self.base();
        (self.unsaved_since(&base), self.incoming_since(&base))
    }

    fn unsaved_since(&self, base: &str) -> Vec<Change> {
        let mut list = self.name_status(&[base]);
        let new = self.run(&["ls-files", "--others", "--exclude-standard", "-z"]);
        list.extend(
            new.unwrap_or_default()
                .split('\0')
                .filter(|p| !p.is_empty())
                .map(|p| Change::new("??", p)),
        );
        list
    }

    /// Each file the repository online changed since `base`.
    fn incoming_since(&self, base: &str) -> Vec<Change> {
        let upstream = self.upstream();
        if !self.has_ref(&upstream) {
            return Vec::new();
        }
        self.name_status(&[base, &upstream])
    }

    /// What differs between `revisions`, as changes.
    fn name_status(&self, revisions: &[&str]) -> Vec<Change> {
        let mut args = vec!["diff", "--name-status", "-z", "--no-renames"];
        args.extend(revisions);
        let out = self.run(&args).unwrap_or_default();
        let fields: Vec<&str> = out.split('\0').filter(|f| !f.is_empty()).collect();
        fields
            .chunks(2)
            .filter_map(|pair| match pair {
                [code, path] => Some(Change::new(code, path)),
                _ => None,
            })
            .collect()
    }

    /// Each change not recorded yet (Git's uncommitted changes), read with
    /// `-z` so paths are never quoted.
    #[must_use]
    pub fn changes(&self) -> Vec<Change> {
        let args = ["status", "--porcelain", "-z", "--untracked-files=all"];
        let out = self.run(&args).unwrap_or_default();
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

    /// The files a failed merge left in conflict.
    #[must_use]
    pub fn conflicted(&self) -> Vec<String> {
        Self::lines(self.run(&["diff", "--name-only", "--diff-filter=U"]))
    }

    /// Puts `edited` files back as last recorded and deletes the `new` ones.
    ///
    /// # Errors
    /// Git's failure.
    pub fn discard(&self, edited: &[String], new: &[String]) -> Result<(), String> {
        if !edited.is_empty() {
            self.run_on(&["checkout", "HEAD"], edited)?;
        }
        if !new.is_empty() {
            self.run_on(&["rm", "-q", "--cached", "--ignore-unmatch"], new)?;
            self.run_on(&["clean", "-fq"], new)?;
        }
        Ok(())
    }

    /// Shows what differs from the repository online for `paths` (all when
    /// empty), on the terminal.
    ///
    /// # Errors
    /// Git's failure.
    pub fn show_diff(&self, paths: &[String]) -> Result<(), String> {
        let base = self.base();
        let mut args = vec!["diff", base.as_str(), "--"];
        args.extend(paths.iter().map(String::as_str));
        process::git_attached(&self.repo, &args)
    }
}
