//! The lines of `repair` before and after linking.

use std::path::Path;

use dotfiles_core::link_plan::{LinkAction, LinkPlan};
use dotfiles_core::place::Place;
use dotfiles_core::status::folder_to_link;
use dotfiles_core::tools::ToolsReport;

use crate::commands::Applied;
use dotfiles_core::manifest::Manifest;

use crate::outcome::{Outcome, PROGRAM};

/// A line per missing tool.
#[must_use]
pub fn missing_tools(report: &ToolsReport) -> Outcome {
    Outcome::lines(
        report
            .missing
            .iter()
            .map(|t| {
                let kind = if t.required { "required" } else { "optional" };
                let hint = if t.hint.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", t.hint)
                };
                format!("Missing {kind} tool: {}{hint}", t.command)
            })
            .collect(),
    )
}

/// A line per planned link.
#[must_use]
pub fn plan(plan: &LinkPlan) -> Outcome {
    Outcome::lines(
        plan.links
            .iter()
            .map(|l| {
                let (t, s) = (l.target.display(), l.source.display());
                match &l.action {
                    LinkAction::Keep => format!("Already linked: {t}"),
                    LinkAction::Create => format!("Link: {t} -> {s}"),
                    LinkAction::Repoint { old } => {
                        format!("Repoint: {t} -> {s} (was {})", old.display())
                    }
                    LinkAction::BackupAndLink => format!("Back up and link: {t} -> {s}"),
                }
            })
            .collect(),
    )
}

/// The dry run's closing lines.
#[must_use]
pub fn dry_run(plan: &LinkPlan, manifest: &Manifest, place: &Place) -> Outcome {
    let mut out = Outcome::default();
    if place.sets_up_mac() && !manifest.steps.is_empty() {
        let names: Vec<&str> = manifest.steps.iter().map(|s| s.name.as_str()).collect();
        out.say(format!("Would run the setup steps: {}", names.join(", ")));
    }
    let s = plan.summary();
    out.say(format!(
        "Dry run: {} to link, {} to repoint, {} to back up and link, {} already linked. Nothing was changed.",
        s.new, s.repoint, s.backup, s.same
    ));
    out
}

/// The note shown when a dry run is made from a development copy.
#[must_use]
pub fn development_note(place: &Place) -> Outcome {
    if !place.is_development_copy() {
        return Outcome::default();
    }
    Outcome::lines(vec![format!(
        "Note: this is a development copy ({}). A real repair runs on {}.",
        place.repo.display(),
        place.live_dir().display()
    )])
}

/// The files an app had saved over their links, which differ from the
/// repository's copy: set aside in `backup` (or, in a dry run, to be).
#[must_use]
pub fn set_aside(targets: &[&str], home: &Path, backup: Option<&Path>) -> Outcome {
    let mut out = Outcome::default();
    for t in targets {
        // Full paths, so a copied command acts on this home (`--home` too);
        // the real home still prints as `~`.
        let path = home.join(t);
        let folder = folder_to_link(t)
            .map(|dir| {
                format!(
                    " If an app saves it, link its folder instead: {PROGRAM} link {}",
                    home.join(dir).display()
                )
            })
            .unwrap_or_default();
        out.say(match backup {
            None => format!(
                "Warning: {} differs from the repository's copy; repair would put the \
                 repository's back and set yours aside.{folder}",
                path.display()
            ),
            Some(b) => format!(
                "Warning: {} differed from the repository's copy; yours is in {}. To keep it: \
                 cp '{}' '{}'.{folder}",
                path.display(),
                b.display(),
                b.join(t).display(),
                path.display()
            ),
        });
    }
    out
}

/// Where the originals went.
#[must_use]
pub fn applied(applied: &Applied) -> Outcome {
    match &applied.backup {
        Some(folder) => Outcome::lines(vec![format!(
            "Original files saved in: {}",
            folder.display()
        )]),
        None => Outcome::default(),
    }
}

/// Repair's warnings about pattern limits.
#[must_use]
pub fn warnings(findings: &[dotfiles_core::audit::Finding]) -> Outcome {
    Outcome::lines(
        findings
            .iter()
            .map(|f| format!("Warning: {}", super::check::line(f)))
            .collect(),
    )
}

/// The note when setup steps are skipped for an alternate home.
#[must_use]
pub fn steps_skipped(manifest: &Manifest) -> Outcome {
    if manifest.steps.is_empty() {
        return Outcome::default();
    }
    Outcome::lines(vec!["Skipped setup steps for alternate home".into()])
}
