//! The status view.

use dotfiles_core::changes::{Change, ChangeKind};
use dotfiles_core::status::{BrewState, ManualTodo, Source, StatusReport, StepState, StepStatus};
use dotfiles_core::tools::ToolsReport;
use dotfiles_core::watcher::Unpushed;

use super::watcher;
use crate::outcome::{Outcome, PROGRAM};

/// `1 commit`, `2 commits`.
#[must_use]
pub fn commits(n: u64) -> String {
    if n == 1 {
        "1 commit".into()
    } else {
        format!("{n} commits")
    }
}

fn branch_state(s: &Source) -> String {
    let branch = s.branch.as_deref().unwrap_or("a detached HEAD");
    let state = if s.changes.is_empty() {
        "clean".to_string()
    } else {
        format!("{} uncommitted change(s)", s.changes.len())
    };
    let push = match s.unpushed {
        Unpushed::Commits(0) => String::new(),
        Unpushed::Commits(n) => format!(", {} to push", commits(n)),
        Unpushed::NotPushed => ", not pushed yet".to_string(),
    };
    format!("{branch}, {state}{push}")
}

fn step(s: &StepStatus) -> String {
    match &s.state {
        StepState::Brew {
            state: BrewState::NoHomebrew,
            ..
        } => "Homebrew is not installed".into(),
        StepState::Brew {
            file,
            state: BrewState::Satisfied,
        } => format!("{file} satisfied"),
        StepState::Brew {
            file,
            state: BrewState::NotSatisfied,
        } => {
            format!("{file} not satisfied; run: {PROGRAM} install")
        }
        StepState::Npm { pinned: Err(e), .. } => format!("pin unreadable: {e}"),
        StepState::Npm {
            pinned: Ok(v),
            ok: true,
            ..
        } => format!("{v} installed (pinned)"),
        StepState::Npm {
            pinned: Ok(v),
            installed,
            ..
        } => format!(
            "{} (pinned: {v}); run: {PROGRAM} install",
            installed.as_deref().unwrap_or("not installed")
        ),
    }
}

fn todo(t: &ManualTodo) -> String {
    match t {
        ManualTodo::Commit { dirty, repo } => {
            format!(
                "commit or discard the {dirty} uncommitted change(s) in {} (apps edit linked files)",
                repo.display()
            )
        }
        ManualTodo::Push { commits: n } => {
            format!(
                "share your {} with your other Macs: {PROGRAM} sync",
                commits(*n)
            )
        }
        ManualTodo::Manifest(text) => text.clone(),
        ManualTodo::AllowWatcher => {
            format!(
                "if you get no alerts, allow {PROGRAM} under System Settings, Login Items & Extensions"
            )
        }
        ManualTodo::FreshSessions => "open fresh shell and agent sessions".into(),
    }
}

fn rows(rows: &[(String, String)]) -> Vec<String> {
    let width = rows.iter().map(|(l, _)| l.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(l, t)| format!("  {l:<width$}  {t}"))
        .collect()
}

fn tools(t: &ToolsReport) -> String {
    let found = if t.found.is_empty() {
        "none found".to_string()
    } else {
        t.found.join(", ")
    };
    let missing: Vec<String> = t
        .missing
        .iter()
        .map(|m| {
            if m.required {
                format!("{} is required ({})", m.command, m.hint)
            } else {
                format!("{} not found (optional)", m.command)
            }
        })
        .collect();
    if missing.is_empty() {
        found
    } else {
        format!("{found}; missing: {}", missing.join("; "))
    }
}

fn links(total: usize, not_linked: &[String]) -> String {
    if not_linked.is_empty() {
        return format!("{total} of {total} linked");
    }
    let sample: Vec<&str> = not_linked.iter().take(3).map(String::as_str).collect();
    format!(
        "{} of {total} not linked (e.g. {}); run: {PROGRAM} install",
        not_linked.len(),
        sample.join(", ")
    )
}

/// The most changes `status` lists.
const LISTED: usize = 10;

/// One change: its kind in a word, then the path.
#[must_use]
pub fn change(c: &Change) -> String {
    let kind = match c.kind {
        ChangeKind::Modified => "modified",
        ChangeKind::New => "new",
        ChangeKind::Deleted => "deleted",
        ChangeKind::Renamed => "renamed",
    };
    format!("  {kind:<8}  {}", c.path)
}

/// The uncommitted changes under the status table, when there are any.
fn changes(out: &mut Outcome, s: &Source) {
    if s.changes.is_empty() {
        return;
    }
    out.say(format!("Uncommitted changes (see them: {PROGRAM} diff):"));
    out.stdout.extend(s.changes.iter().take(LISTED).map(change));
    if s.changes.len() > LISTED {
        out.say(format!("  ... and {} more", s.changes.len() - LISTED));
    }
}

/// The status view.
#[must_use]
pub fn report(report: &StatusReport) -> Outcome {
    let mut out = Outcome::lines(vec!["Status".into()]);
    match report {
        StatusReport::DevelopmentCopy { source, live } => {
            let text = format!(
                "{} is a development copy ({})",
                source.repo.display(),
                branch_state(source)
            );
            out.stdout.extend(rows(&[("Source".into(), text)]));
            out.say(format!(
                "  Live files use {}; run `{PROGRAM} status` there to see this Mac.",
                live.display()
            ));
            changes(&mut out, source);
        }
        StatusReport::Machine { source, todos, .. } => {
            out.stdout.extend(rows(&machine_rows(report)));
            changes(&mut out, source);
            if !todos.is_empty() {
                out.say("To do by hand:");
                out.stdout
                    .extend(todos.iter().map(|t| format!("  - {}", todo(t))));
            }
        }
    }
    out
}

/// The rows of the live checkout's (or an alternate home's) status.
fn machine_rows(report: &StatusReport) -> Vec<(String, String)> {
    let StatusReport::Machine {
        source,
        links: total,
        not_linked,
        tools: t,
        steps,
        watcher: w,
        ..
    } = report
    else {
        return Vec::new();
    };
    let mut table = vec![
        (
            "Source".to_string(),
            format!("{} on {}", source.repo.display(), branch_state(source)),
        ),
        ("Links".to_string(), links(*total, not_linked)),
    ];
    if let Some(t) = t {
        table.push(("Tools".into(), tools(t)));
    }
    match steps {
        Some(list) => table.extend(list.iter().map(|s| (s.name.clone(), step(s)))),
        None => table.push(("Steps".into(), "not checked for an alternate home".into())),
    }
    table.push(("Watcher".into(), watcher::state(*w)));
    table
}
