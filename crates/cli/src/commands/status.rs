//! `dotfiles status`: what is set up on this Mac and what is left to do by hand.

use dotfiles_core::link_plan::LinkAction;
use dotfiles_core::manifest::{Manifest, Step, StepKind};
use dotfiles_core::npm::is_current;
use dotfiles_core::status::{
    self, BrewState, LinkStatus, RunFacts, Source, StatusReport, StepState, StepStatus,
};
use dotfiles_core::tools::ToolsReport;

use super::{Ctx, links, steps::pinned, watcher};
use crate::error::Error;
use crate::outcome::Outcome;
use crate::present::status as present;
use crate::system::{links as fs_links, repo};

/// Shows the status, with every link when `links`; exit 1 when something is
/// not set up.
///
/// # Errors
/// The manifest's or the link preflight's refusal.
pub fn status(ctx: &Ctx<'_>, links: bool, out: &mut Outcome) -> Result<(), Error> {
    let manifest = repo::manifest(&ctx.place.repo)?;
    let report = report(ctx, &manifest, &RunFacts::default())?;
    out.append(present::report(&report, links));
    if report.problems() > 0 {
        out.code = out.code.max(1);
    }
    Ok(())
}

/// Reads the state of this Mac.
///
/// # Errors
/// The link preflight's refusal.
pub fn report(ctx: &Ctx<'_>, manifest: &Manifest, facts: &RunFacts) -> Result<StatusReport, Error> {
    let place = &ctx.place;
    let git = ctx.git();
    let source = Source {
        repo: place.repo.clone(),
        branch: git.branch(),
        default_branch: git.default_branch(),
        changes: git.unsaved(),
        remote: ctx.remote(),
    };
    if place.is_development_copy() {
        return Ok(StatusReport::DevelopmentCopy {
            source,
            live: place.live_dir(),
        });
    }
    let found = |c: &str| ctx.ext.tools.found(c);
    let plan = links::plan(manifest, place)?;
    let tools = (!manifest.tools.is_empty()).then(|| ToolsReport::check(manifest, found));
    let sets_up = place.sets_up_mac();
    // None: not checked, for an alternate home.
    let steps = (sets_up || manifest.steps.is_empty())
        .then(|| manifest.steps.iter().filter_map(|s| step(ctx, s)).collect());
    let todos = if sets_up {
        let exists = |p: &str| fs_links::exists(&place.home.join(p));
        status::todos(manifest, &source, facts, found, exists)
    } else {
        Vec::new()
    };
    Ok(StatusReport::Machine {
        source,
        // The plan keeps the manifest's order, so each link pairs with its entry.
        links: manifest
            .links
            .iter()
            .zip(&plan.links)
            .map(|(entry, planned)| LinkStatus {
                target: planned.target_rel.clone(),
                source: entry.source.clone(),
                linked: planned.action == LinkAction::Keep,
            })
            .collect(),
        tools,
        steps,
        watcher: watcher::state(ctx, manifest.watcher_default),
        todos,
    })
}

fn step(ctx: &Ctx<'_>, step: &Step) -> Option<StepStatus> {
    let ext = &ctx.ext;
    let state = match &step.kind {
        StepKind::Script { .. } => return None,
        StepKind::BrewBundle { file } => {
            let state = if !ext.tools.found("brew") {
                BrewState::NoHomebrew
            } else if ext.homebrew.satisfied(&ctx.place.repo.join(file)) {
                BrewState::Satisfied
            } else {
                BrewState::NotSatisfied
            };
            StepState::Brew {
                file: file.clone(),
                state,
            }
        }
        StepKind::NpmGlobal {
            package,
            version_file,
            command,
        } => {
            let pinned = pinned(&ctx.place.repo, version_file);
            let installed = if ext.tools.found("npm") {
                ext.npm.installed(package)
            } else {
                None
            };
            let command_found = command.as_deref().is_none_or(|c| ext.tools.found(c));
            let ok = pinned
                .as_ref()
                .is_ok_and(|v| is_current(installed.as_deref(), v, command_found));
            StepState::Npm {
                pinned,
                installed,
                ok,
            }
        }
    };
    Some(StepStatus {
        name: step.name.clone(),
        state,
    })
}
