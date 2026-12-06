//! Deciding what to do with each link target.

use std::path::{Path, PathBuf};

/// What is at a link target now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetState {
    /// Nothing there (not even a broken link).
    Missing,
    /// A symbolic link.
    Link {
        /// Where the link points, as stored.
        dest: PathBuf,
        /// Whether it already resolves to the source.
        resolves_to_source: bool,
        /// Whether it points into a checkout of a dotfiles repository
        /// (another clone, or a source path that was since renamed).
        into_checkout: bool,
    },
    /// A real file or folder.
    Other,
}

/// What install does with one link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkAction {
    /// Already correct; nothing to do.
    Keep,
    /// Create a new link.
    Create,
    /// Replace a link that points into a checkout, without a backup.
    Repoint {
        /// The old destination, for messages and rollback.
        old: PathBuf,
    },
    /// Move what is there to the backup folder, then link.
    BackupAndLink,
}

/// Decides the action for one target.
#[must_use]
pub fn plan(state: &TargetState) -> LinkAction {
    match state {
        TargetState::Missing => LinkAction::Create,
        TargetState::Link {
            resolves_to_source: true,
            ..
        } => LinkAction::Keep,
        TargetState::Link {
            dest,
            into_checkout: true,
            ..
        } => LinkAction::Repoint { old: dest.clone() },
        TargetState::Link { .. } | TargetState::Other => LinkAction::BackupAndLink,
    }
}

/// True when an absolute link destination lies inside a dotfiles checkout,
/// judged by `is_checkout` on each ancestor folder.
pub fn points_into_checkout(dest: &Path, is_checkout: impl Fn(&Path) -> bool) -> bool {
    if !dest.is_absolute() {
        return false;
    }
    dest.ancestors()
        .skip(1)
        .take_while(|p| *p != Path::new("/"))
        .any(is_checkout)
}

/// Counts of planned actions, for the summary line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// Links already correct.
    pub same: usize,
    /// New links.
    pub new: usize,
    /// Links repointed without a backup.
    pub repoint: usize,
    /// Targets backed up, then linked.
    pub backup: usize,
}

impl Summary {
    /// Tallies a list of actions.
    #[must_use]
    pub fn of<'a>(actions: impl IntoIterator<Item = &'a LinkAction>) -> Self {
        let mut s = Self::default();
        for a in actions {
            match a {
                LinkAction::Keep => s.same += 1,
                LinkAction::Create => s.new += 1,
                LinkAction::Repoint { .. } => s.repoint += 1,
                LinkAction::BackupAndLink => s.backup += 1,
            }
        }
        s
    }
}

/// One link to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedLink {
    /// The repository source.
    pub source: PathBuf,
    /// The target under home.
    pub target: PathBuf,
    /// The target relative to home, for messages.
    pub target_rel: String,
    /// What to do.
    pub action: LinkAction,
}

/// Every link of the manifest, with what to do at each target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkPlan {
    /// The links, in manifest order.
    pub links: Vec<PlannedLink>,
}

impl LinkPlan {
    /// Counts by action.
    #[must_use]
    pub fn summary(&self) -> Summary {
        Summary::of(self.links.iter().map(|l| &l.action))
    }

    /// Targets (relative to home) that are not linked yet.
    #[must_use]
    pub fn not_linked(&self) -> Vec<&str> {
        self.links
            .iter()
            .filter(|l| l.action != LinkAction::Keep)
            .map(|l| l.target_rel.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(resolves: bool, ours: bool) -> TargetState {
        TargetState::Link {
            dest: "/x".into(),
            resolves_to_source: resolves,
            into_checkout: ours,
        }
    }

    #[test]
    fn plans_each_state() {
        assert_eq!(plan(&TargetState::Missing), LinkAction::Create);
        assert_eq!(plan(&link(true, true)), LinkAction::Keep);
        assert_eq!(
            plan(&link(false, true)),
            LinkAction::Repoint { old: "/x".into() }
        );
        assert_eq!(plan(&link(false, false)), LinkAction::BackupAndLink);
        assert_eq!(plan(&TargetState::Other), LinkAction::BackupAndLink);
    }

    #[test]
    fn finds_checkout_ancestors() {
        let is = |p: &Path| p == Path::new("/h/.dotfiles");
        assert!(points_into_checkout(Path::new("/h/.dotfiles/old/name"), is));
        assert!(!points_into_checkout(Path::new("/h/other/x"), is));
        assert!(!points_into_checkout(Path::new("relative/x"), is));
    }
}
