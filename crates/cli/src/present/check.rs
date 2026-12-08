//! The audit's findings.

use super::words::plural;
use dotfiles_core::audit::{Finding, FindingKind};
use dotfiles_core::manifest::FILE_NAME;

use crate::outcome::Outcome;

/// One finding as a line.
#[must_use]
pub fn line(f: &Finding) -> String {
    let at = match f.line {
        Some(n) => format!("{}:{n}", f.path),
        None => f.path.clone(),
    };
    match &f.kind {
        FindingKind::InvalidManifest(e) => format!("{FILE_NAME}: {e}"),
        FindingKind::MissingSource => {
            format!("{FILE_NAME}: link source does not exist: {}", f.path)
        }
        FindingKind::SensitiveName => format!("{at}: sensitive file name; never track credentials"),
        FindingKind::UnderSsh => format!("{at}: lives under .ssh; never track SSH material"),
        FindingKind::Token(name) => format!("{at}: matches the {name} pattern"),
        FindingKind::MachinePath => format!(
            "note: {at}: mentions a /Users home path; fine on your Macs with the same user name"
        ),
        FindingKind::NoReadme => format!("{at}: folder has no README.md"),
        FindingKind::NotCovered => {
            format!("{at}: not covered by any [[link]] in {FILE_NAME}; add a link or move it")
        }
        FindingKind::BrewfileLine => {
            format!("{at}: unrecognised line; expected brew, cask, or tap")
        }
        FindingKind::OverLimit {
            pattern,
            count,
            max,
            advice,
        } => {
            let advice = if advice.is_empty() {
                String::new()
            } else {
                format!("; {advice}")
            };
            format!("{at}: '{pattern}' appears {count} times (at most {max}){advice}")
        }
    }
}

/// The report of `check`: each finding, then a pass or the number of
/// problems (exit 1). Notes alone still pass.
#[must_use]
pub fn report((findings, files): &(Vec<Finding>, usize)) -> Outcome {
    let mut out = Outcome::lines(findings.iter().map(line).collect());
    match findings.iter().filter(|f| !f.kind.is_note()).count() {
        0 => out.say(format!("Check passed: {files} files")),
        problems => {
            out.warn(format!("{} found", plural(problems, "problem")));
            out.code = 1;
        }
    }
    out
}
