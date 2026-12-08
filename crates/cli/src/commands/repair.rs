//! `dotfiles repair`: make this Mac match the repository: link everything, run
//! the setup steps, set up the watcher. `init` and `sync` run it too.

use dotfiles_core::audit;
use dotfiles_core::link_plan::LinkPlan;
use dotfiles_core::manifest::Manifest;
use dotfiles_core::status::{LinkState, Replaced, RunFacts, StepStatus};
use dotfiles_core::tools::{ToolsReport, missing_step_command};
use dotfiles_core::watcher::Choice;

use super::{Ctx, links, require_live, status, steps, watcher};
use crate::error::Error;
use crate::outcome::{Outcome, PROGRAM};
use crate::present::{
    errors, repair as present, status as present_status, steps as present_steps,
    watcher as present_watcher,
};
use crate::system::repo;

/// Repair options.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Only say what would change.
    pub dry_run: bool,
    /// Turn the watcher off and remember that.
    pub no_watcher: bool,
    /// After `sync` brought something in: HEAD before; unchanged steps are skipped.
    pub since: Option<String>,
}

impl Options {
    fn choice(&self) -> Choice {
        if self.no_watcher {
            Choice::Off
        } else {
            Choice::Saved
        }
    }
}

/// Runs the repair.
///
/// # Errors
/// A refusal before linking, or a linking failure (rolled back).
pub fn repair(ctx: &Ctx<'_>, opts: &Options, out: &mut Outcome) -> Result<(), Error> {
    let place = &ctx.place;
    let manifest = repo::manifest(&place.repo)?;
    if !opts.dry_run {
        require_live(ctx, "repair")?;
    }
    let plan = links::plan(&manifest, place)?;
    let found = |c: &str| ctx.ext.tools.found(c);
    let tools = ToolsReport::check(&manifest, found);
    out.append(present::missing_tools(&tools));
    let required = tools.missing_required();
    if !required.is_empty() && !opts.dry_run && place.sets_up_mac() {
        return Err(Error::ToolsMissing(required));
    }
    out.append(present::warnings(&limit_warnings(ctx, &manifest)));
    out.append(present::plan(&plan));
    let differing: Vec<&str> = plan
        .links
        .iter()
        .filter(|l| links::state(&l.target, &l.source) == LinkState::Replaced(Replaced::Differs))
        .map(|l| l.target_rel.as_str())
        .collect();
    if opts.dry_run {
        out.append(present::set_aside(&differing, &place.home, None));
        return preview(ctx, &manifest, &plan, opts, out);
    }
    if let Some(c) = missing_step_command(&manifest, found).filter(|_| place.sets_up_mac()) {
        return Err(Error::StepCommandMissing(c));
    }
    let applied = links::apply(&plan, &ctx.backups())?;
    out.append(present::applied(&applied));
    out.append(present::set_aside(
        &differing,
        &place.home,
        applied.backup.as_deref(),
    ));
    let (mut failed, checked) = if place.sets_up_mac() {
        let report = steps::run(ctx, &manifest, opts.since.as_deref(), out);
        out.append(present_steps::unchanged(&report));
        (report.failed, report.checked)
    } else {
        out.append(present::steps_skipped(&manifest));
        (Vec::new(), Vec::new())
    };
    let watch_changed = watcher_step(ctx, &manifest, opts, &mut failed, out);
    let facts = RunFacts {
        linked_now: applied.linked_now,
        watch_changed,
    };
    finish(ctx, &manifest, &facts, &failed, &checked, out)
}

/// The pattern limits only; reads only the files they name.
fn limit_warnings(ctx: &Ctx<'_>, manifest: &Manifest) -> Vec<audit::Finding> {
    let files: Vec<audit::RepoFile> = manifest
        .check
        .limits
        .iter()
        .flat_map(|l| l.files.iter().cloned())
        .map(|path| repo::file(&ctx.place.repo, path))
        .collect();
    audit::limits(&files, manifest)
}

/// The rest of a dry run: the watcher, and the summary.
fn preview(
    ctx: &Ctx<'_>,
    manifest: &Manifest,
    plan: &LinkPlan,
    opts: &Options,
    out: &mut Outcome,
) -> Result<(), Error> {
    let place = &ctx.place;
    out.append(present::development_note(place));
    let report = watcher::apply(ctx, opts.choice(), manifest.watcher_default, true)?;
    out.append(present_watcher::report(&report));
    out.append(present::dry_run(plan, manifest, place));
    Ok(())
}

/// Sets up the watcher like a step: a failure is reported, not fatal.
/// Returns true when the agent was written.
fn watcher_step(
    ctx: &Ctx<'_>,
    manifest: &Manifest,
    opts: &Options,
    failed: &mut Vec<String>,
    out: &mut Outcome,
) -> bool {
    match watcher::apply(ctx, opts.choice(), manifest.watcher_default, false) {
        Ok(report) => {
            out.append(present_watcher::report(&report));
            report.written()
        }
        Err(e) => {
            out.warn(format!("Step failed: Watcher ({})", errors::message(&e)));
            failed.push("Watcher".into());
            false
        }
    }
}

/// Ends with the status view, and exit 1 when anything is wrong.
fn finish(
    ctx: &Ctx<'_>,
    manifest: &Manifest,
    facts: &RunFacts,
    failed: &[String],
    checked: &[StepStatus],
    out: &mut Outcome,
) -> Result<(), Error> {
    let report = status::report(ctx, manifest, facts, checked)?;
    out.append(present_status::report(&report, false));
    if failed.is_empty() && report.problems() == 0 {
        out.say("Done: this Mac matches the repository.");
        return Ok(());
    }
    if !failed.is_empty() {
        out.warn(format!("Failed steps: {}", failed.join(", ")));
    }
    out.warn(format!(
        "Finished with problems. Fix them and run again: {PROGRAM} repair"
    ));
    out.code = out.code.max(1);
    Ok(())
}
