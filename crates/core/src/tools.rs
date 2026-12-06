//! The manifest's tools: which are on PATH, which are missing.

use crate::manifest::{Manifest, Tool};

/// The tools the manifest lists, split by whether they are on PATH.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolsReport {
    /// Commands found.
    pub found: Vec<String>,
    /// Tools missing.
    pub missing: Vec<Tool>,
}

impl ToolsReport {
    /// Checks every tool; `found` says whether a command is on PATH.
    #[must_use]
    pub fn check(manifest: &Manifest, found: impl Fn(&str) -> bool) -> Self {
        let (have, missing): (Vec<&Tool>, Vec<&Tool>) =
            manifest.tools.iter().partition(|t| found(&t.command));
        Self {
            found: have.into_iter().map(|t| t.command.clone()).collect(),
            missing: missing.into_iter().cloned().collect(),
        }
    }

    /// The required tools that are missing.
    #[must_use]
    pub fn missing_required(&self) -> Vec<String> {
        self.missing
            .iter()
            .filter(|t| t.required)
            .map(|t| t.command.clone())
            .collect()
    }
}

/// The first command a setup step needs that is not on PATH.
#[must_use]
pub fn missing_step_command(manifest: &Manifest, found: impl Fn(&str) -> bool) -> Option<String> {
    manifest
        .steps
        .iter()
        .flat_map(|s| {
            let implied = s.kind.implied_commands().iter().map(|c| (*c).to_string());
            implied.chain(s.requires.iter().cloned())
        })
        .find(|c| !found(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        let text = "[[link]]\nsource = \"a\"\ntarget = \".a\"\n\n[[tool]]\ncommand = \"a\"\nrequired = true\n\n[[tool]]\ncommand = \"b\"\n\n\
                    [[step]]\nname = \"P\"\nkind = \"brew-bundle\"\nfile = \"Brewfile\"\n";
        Manifest::parse(text).unwrap()
    }

    #[test]
    fn splits_found_and_missing() {
        let r = ToolsReport::check(&manifest(), |c| c == "b");
        assert_eq!(r.found, vec!["b"]);
        assert_eq!(r.missing_required(), vec!["a"]);
    }

    #[test]
    fn finds_a_missing_step_command() {
        assert_eq!(
            missing_step_command(&manifest(), |_| false),
            Some("brew".into())
        );
        assert_eq!(missing_step_command(&manifest(), |_| true), None);
    }
}
