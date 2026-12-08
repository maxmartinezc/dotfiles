//! Deciding whether a setup step runs.

use crate::manifest::Step;

/// What to do with one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepDecision {
    /// Run it.
    Run,
    /// Skip it: its watched files did not change in what sync brought in.
    Unchanged,
    /// Skip it: a step it needs failed or was skipped for that reason.
    Blocked {
        /// The step it needs.
        by: String,
    },
}

/// Decides a step. `stopped` lists steps that failed or were blocked;
/// `changed` is `None` on init or repair (every step runs), otherwise
/// whether the step's watched files changed in what sync brought in.
#[must_use]
pub fn decide(step: &Step, stopped: &[String], changed: Option<bool>) -> StepDecision {
    if let Some(by) = step.needs.iter().find(|n| stopped.contains(n)) {
        return StepDecision::Blocked { by: by.clone() };
    }
    match changed {
        Some(false) => StepDecision::Unchanged,
        _ => StepDecision::Run,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::StepKind;
    use crate::paths::Anchored;

    fn step(needs: &[&str]) -> Step {
        Step {
            name: "s".into(),
            kind: StepKind::Script {
                run: Anchored::Repo("x.sh".into()),
            },
            needs: needs.iter().map(|n| (*n).to_string()).collect(),
            requires: Vec::new(),
            watch: Vec::new(),
        }
    }

    #[test]
    fn decides_each_case() {
        assert_eq!(decide(&step(&[]), &[], None), StepDecision::Run);
        assert_eq!(decide(&step(&[]), &[], Some(true)), StepDecision::Run);
        assert_eq!(
            decide(&step(&[]), &[], Some(false)),
            StepDecision::Unchanged
        );
        let stopped = vec!["a".to_string()];
        assert_eq!(
            decide(&step(&["a"]), &stopped, None),
            StepDecision::Blocked { by: "a".into() }
        );
    }
}
