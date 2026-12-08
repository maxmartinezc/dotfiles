//! Linking: plan each target, then apply the plan with backups, verify it,
//! and roll this run's changes back if anything fails.

use std::path::{Path, PathBuf};

use dotfiles_core::link_plan::{self, LinkAction, LinkPlan, PlannedLink, TargetState};
use dotfiles_core::manifest::Manifest;
use dotfiles_core::place::Place;
use dotfiles_core::status::{LinkState, Replaced};

use crate::error::Error;
use crate::system::backups::Backups;
use crate::system::{files, links};

/// What applying the plan did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// Targets (relative to home) linked in this run.
    pub linked_now: Vec<String>,
    /// The backup folder, when something was backed up.
    pub backup: Option<PathBuf>,
}

/// Checks every source and parent, and decides what to do at each target.
///
/// # Errors
/// [`Error::MissingSource`] or [`Error::BlockedParent`].
pub fn plan(manifest: &Manifest, place: &Place) -> Result<LinkPlan, Error> {
    let mut planned = Vec::new();
    for l in &manifest.links {
        let source = place.repo.join(&l.source);
        let target = place.home.join(&l.target);
        if !links::exists(&source) {
            return Err(Error::MissingSource(source));
        }
        if let Some(p) = links::blocked_parent(&target, &place.home) {
            return Err(Error::BlockedParent(p));
        }
        let action = link_plan::plan(&links::state(&target, &source));
        planned.push(PlannedLink {
            source,
            target,
            target_rel: l.target.clone(),
            action,
        });
    }
    Ok(LinkPlan { links: planned })
}

/// How the regular file at `target`, where the link to `source` should be,
/// compares with the repository's copy.
pub fn compare(target: &Path, source: &Path) -> Replaced {
    if files::same_content(target, source) {
        Replaced::Same
    } else {
        Replaced::Differs
    }
}

/// How a regular file at `target` compares with `source`; `None` when no
/// regular file is there.
pub fn replaced(target: &Path, source: &Path) -> Option<Replaced> {
    (links::state(target, source) == TargetState::Other).then(|| compare(target, source))
}

/// What is at a planned link's target. Only a target the plan would back up
/// can hold a regular file, so only those are looked at again.
pub fn state(planned: &PlannedLink) -> LinkState {
    match planned.action {
        LinkAction::Keep => LinkState::Linked,
        LinkAction::BackupAndLink => replaced(&planned.target, &planned.source)
            .map_or(LinkState::NotLinked, LinkState::Replaced),
        LinkAction::Create | LinkAction::Repoint { .. } => LinkState::NotLinked,
    }
}

/// This run's changes, to undo them.
#[derive(Default)]
struct Journal {
    created: Vec<PathBuf>,
    moved: Vec<(PathBuf, PathBuf)>,
    repointed: Vec<(PathBuf, PathBuf)>,
}

/// Applies every action, then verifies every link.
///
/// # Errors
/// [`Error::LinkFailed`] after rolling back this run's changes.
pub fn apply(plan: &LinkPlan, backups: &Backups) -> Result<Applied, Error> {
    let mut journal = Journal::default();
    match apply_all(plan, backups, &mut journal).and_then(|()| verify(plan)) {
        Ok(()) => Ok(Applied {
            linked_now: plan.not_linked().into_iter().map(String::from).collect(),
            backup: (!journal.moved.is_empty()).then(|| backups.folder()),
        }),
        Err(reason) => {
            rollback(&journal, backups);
            Err(Error::LinkFailed(reason))
        }
    }
}

fn apply_all(plan: &LinkPlan, backups: &Backups, journal: &mut Journal) -> Result<(), String> {
    for l in &plan.links {
        match &l.action {
            LinkAction::Keep => continue,
            LinkAction::Create => {}
            LinkAction::Repoint { old } => {
                links::unlink(&l.target)?;
                journal.repointed.push((l.target.clone(), old.clone()));
            }
            LinkAction::BackupAndLink => {
                let saved = backups.save(&l.target)?;
                journal.moved.push((saved, l.target.clone()));
            }
        }
        links::link(&l.source, &l.target)?;
        journal.created.push(l.target.clone());
    }
    Ok(())
}

fn verify(plan: &LinkPlan) -> Result<(), String> {
    let wrong = plan.links.iter().find(|l| {
        !matches!(
            links::state(&l.target, &l.source),
            TargetState::Link {
                resolves_to_source: true,
                ..
            }
        )
    });
    wrong.map_or(Ok(()), |l| {
        Err(format!("link verification failed: {}", l.target.display()))
    })
}

fn rollback(journal: &Journal, backups: &Backups) {
    for t in journal.created.iter().rev() {
        let _ = links::unlink(t);
    }
    for (saved, target) in journal.moved.iter().rev() {
        let _ = Backups::restore(saved, target);
    }
    for (target, old) in journal.repointed.iter().rev() {
        let _ = links::link(old, target);
    }
    backups.tidy();
}
