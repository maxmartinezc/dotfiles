//! Step events and skipped steps, in words.

use crate::commands::{StepEvent, StepsReport};
use crate::outcome::{Outcome, PROGRAM};

/// One step event: progress on standard output, trouble on standard error.
#[must_use]
pub fn event(event: &StepEvent) -> Outcome {
    let mut out = Outcome::default();
    match event {
        StepEvent::BrewSatisfied { file } => {
            out.say(format!("Homebrew packages: {file} already satisfied"));
        }
        StepEvent::BrewInstalling { file } => {
            out.say(format!(
                "Installing missing Homebrew packages from {file} (no upgrades)..."
            ));
        }
        StepEvent::NpmCurrent { package, version } => {
            out.say(format!("{package} {version} is already installed"));
        }
        StepEvent::NpmInstalling {
            package,
            version,
            was,
        } => out.say(format!(
            "Installing {package}@{version} (current: {})",
            was.as_deref().unwrap_or("absent")
        )),
        StepEvent::NpmUnverified { package } => {
            out.warn(format!(
                "{package} could not be verified after installation"
            ));
        }
        StepEvent::BadPin { file, reason } => out.warn(format!("{file}: {reason}")),
        StepEvent::Blocked { step, by } => out.warn(format!("Skipping {step} because {by} failed")),
        StepEvent::Failed { step } => out.warn(format!("Step failed: {step}")),
    }
    out
}

/// The steps skipped after `sync` brought something in, because their files did not change.
#[must_use]
pub fn unchanged(report: &StepsReport) -> Outcome {
    if report.unchanged.is_empty() {
        return Outcome::default();
    }
    Outcome::lines(vec![format!(
        "Unchanged by what came in, skipped: {} (run them all with: {PROGRAM} repair)",
        report.unchanged.join(", ")
    )])
}
