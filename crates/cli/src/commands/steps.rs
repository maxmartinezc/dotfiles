//! Running the manifest's setup steps in order, printing each event as it
//! happens so it comes before the step's own output.

use dotfiles_core::manifest::{Manifest, Step, StepKind};
use dotfiles_core::npm::{is_current, parse_pin};

use dotfiles_core::status::{BrewState, StepState, StepStatus};
use dotfiles_core::steps::{StepDecision, decide};

use super::Ctx;
use crate::outcome::Outcome;
use crate::present::steps::event;
use crate::system::{git::Git, repo};

/// Something that happened while the steps ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepEvent {
    /// A Brewfile is already satisfied.
    BrewSatisfied { file: String },
    /// Installing what a Brewfile lacks.
    BrewInstalling { file: String },
    /// The pinned npm package is current.
    NpmCurrent { package: String, version: String },
    /// Installing the pinned npm package.
    NpmInstalling {
        package: String,
        version: String,
        was: Option<String>,
    },
    /// The npm package is not as pinned after installing.
    NpmUnverified { package: String },
    /// The pin file cannot be used.
    BadPin { file: String, reason: String },
    /// A step was skipped because a step it needs failed.
    Blocked { step: String, by: String },
    /// A step failed.
    Failed { step: String },
}

/// What happened to the steps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepsReport {
    /// Steps that failed.
    pub failed: Vec<String>,
    /// Steps skipped because their files did not change in what sync brought in.
    pub unchanged: Vec<String>,
    /// What running found out about steps that `status` also checks, so the
    /// closing status need not ask Homebrew or npm again.
    pub checked: Vec<StepStatus>,
}

/// Runs every step. After sync brings changes in, `since` is HEAD before the pull and a
/// step runs only when its watched files changed; `None` runs them all.
pub fn run(
    ctx: &Ctx<'_>,
    manifest: &Manifest,
    since: Option<&str>,
    out: &mut Outcome,
) -> StepsReport {
    let git = ctx.git();
    let mut report = StepsReport::default();
    let mut brew_done = false;
    // Failed or blocked steps, which block the steps that need them.
    let mut stopped: Vec<String> = Vec::new();
    for step in &manifest.steps {
        let name = step.name.clone();
        match decide(step, &stopped, since.map(|s| changed(git, step, s))) {
            StepDecision::Unchanged => report.unchanged.push(name),
            StepDecision::Blocked { by } => {
                out.append(event(&StepEvent::Blocked {
                    step: name.clone(),
                    by,
                }));
                stopped.push(name);
            }
            StepDecision::Run if run_one(ctx, step, brew_done, out, &mut report.checked) => {
                brew_done |= matches!(step.kind, StepKind::BrewBundle { .. });
            }
            StepDecision::Run => {
                out.append(event(&StepEvent::Failed { step: name.clone() }));
                report.failed.push(name.clone());
                stopped.push(name);
            }
        }
    }
    report
}

fn changed(git: &Git, step: &Step, since: &str) -> bool {
    !step.watch.is_empty()
        && git
            .changed_since(since, &step.watch)
            .is_none_or(|files| !files.is_empty())
}

fn run_one(
    ctx: &Ctx<'_>,
    step: &Step,
    brew_done: bool,
    out: &mut Outcome,
    checked: &mut Vec<StepStatus>,
) -> bool {
    let place = &ctx.place;
    let mut seen = |state| {
        checked.push(StepStatus {
            name: step.name.clone(),
            state,
        });
    };
    match &step.kind {
        StepKind::BrewBundle { file } => brew(ctx, file, out, &mut seen),
        StepKind::Script { run } => {
            let (repo, home) = (place.repo.to_string_lossy(), place.home.to_string_lossy());
            let mut env = vec![
                ("DOTFILES_REPO", repo.as_ref()),
                ("DOTFILES_HOME", home.as_ref()),
            ];
            if brew_done {
                env.push(("DOTFILES_BREW_DONE", "1"));
            }
            ctx.ext
                .scripts
                .run(&run.resolve(&place.repo, &place.home), &env)
        }
        StepKind::NpmGlobal {
            package,
            version_file,
            command,
        } => npm(
            ctx,
            Npm {
                package,
                version_file,
                command: command.as_deref(),
            },
            out,
            &mut seen,
        ),
    }
}

/// Installs what the Brewfile `file` lists. When nothing was missing, that
/// is `seen`; after an install, the closing status checks again.
fn brew(ctx: &Ctx<'_>, file: &str, out: &mut Outcome, seen: &mut impl FnMut(StepState)) -> bool {
    let path = ctx.place.repo.join(file);
    if ctx.ext.homebrew.satisfied(&path) {
        out.append(event(&StepEvent::BrewSatisfied { file: file.into() }));
        seen(StepState::Brew {
            file: file.into(),
            state: BrewState::Satisfied,
        });
        return true;
    }
    out.append(event(&StepEvent::BrewInstalling { file: file.into() }));
    ctx.ext.homebrew.install(&path)
}

/// The version pinned in `file`, or why it cannot be used.
///
/// # Errors
/// A message when the file is missing or not a plain version.
pub fn pinned(repo: &std::path::Path, file: &str) -> Result<String, String> {
    let bytes = repo::read(repo, file).ok_or_else(|| "cannot be read".to_string())?;
    parse_pin(&String::from_utf8_lossy(&bytes))
}

/// An `npm-global` step's settings.
struct Npm<'a> {
    package: &'a str,
    version_file: &'a str,
    command: Option<&'a str>,
}

/// Installs the pinned version when another is installed; what it then
/// finds installed is `seen`.
fn npm(
    ctx: &Ctx<'_>,
    Npm {
        package,
        version_file,
        command,
    }: Npm<'_>,
    out: &mut Outcome,
    seen: &mut impl FnMut(StepState),
) -> bool {
    let wanted = match pinned(&ctx.place.repo, version_file) {
        Ok(v) => v,
        Err(reason) => {
            out.append(event(&StepEvent::BadPin {
                file: version_file.into(),
                reason,
            }));
            return false;
        }
    };
    let was = ctx.ext.npm.installed(package);
    let installed = if was.as_deref() == Some(wanted.as_str()) {
        out.append(event(&StepEvent::NpmCurrent {
            package: package.into(),
            version: wanted.clone(),
        }));
        was
    } else {
        let e = StepEvent::NpmInstalling {
            package: package.into(),
            version: wanted.clone(),
            was,
        };
        out.append(event(&e));
        if !ctx.ext.npm.install(package, &wanted) {
            return false;
        }
        ctx.ext.npm.installed(package)
    };
    let command_found = command.is_none_or(|c| ctx.ext.tools.found(c));
    let ok = is_current(installed.as_deref(), &wanted, command_found);
    seen(StepState::Npm {
        pinned: Ok(wanted),
        installed,
        ok,
    });
    if !ok {
        out.append(event(&StepEvent::NpmUnverified {
            package: package.into(),
        }));
    }
    ok
}
