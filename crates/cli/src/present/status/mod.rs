//! The status view.

use dotfiles_core::changes::{Change, ChangeKind};
use dotfiles_core::status::{
    BrewState, LinkState, LinkStatus, Source, StatusReport, StepState, StepStatus,
};
use dotfiles_core::tools::ToolsReport;

use super::style::{attention, ok, problem, section};
use super::watcher;
use crate::outcome::{Outcome, PROGRAM};
use todo::todo;

/// `1 change`, `2 changes`.
#[must_use]
pub fn count(n: usize) -> String {
    plural(n, "change")
}

/// `1 file`, `2 files`: `n` of `noun`, which takes an `s` for more than one.
#[must_use]
pub fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The repository's state: saved or not (the list below names where to), and
/// the branch when unusual.
fn source_state(s: &Source) -> String {
    let state = if s.changes.is_empty() {
        ok(&format!("up to date with {}", s.remote))
    } else {
        attention(&format!("{} not saved yet", count(s.changes.len())))
    };
    match s.branch.as_deref() {
        Some(b) if b == s.default_branch => state,
        Some(b) => format!(
            "{state}{}",
            attention(&format!("; on branch {b}, not {}", s.default_branch))
        ),
        None => format!("{state}{}", attention("; on no branch")),
    }
}

fn step(s: &StepStatus) -> String {
    match &s.state {
        StepState::Brew {
            state: BrewState::NoHomebrew,
            ..
        } => problem("Homebrew is not installed"),
        StepState::Brew {
            file,
            state: BrewState::Satisfied,
        } => ok(&format!("{file} satisfied")),
        StepState::Brew {
            file,
            state: BrewState::NotSatisfied,
        } => attention(&format!("{file} not satisfied; run: {PROGRAM} repair")),
        StepState::Npm { pinned: Err(e), .. } => problem(&format!("pin unreadable: {e}")),
        StepState::Npm {
            pinned: Ok(v),
            ok: true,
            ..
        } => ok(&format!("{v} installed (pinned)")),
        StepState::Npm {
            pinned: Ok(v),
            installed,
            ..
        } => attention(&format!(
            "{} (pinned: {v}); run: {PROGRAM} repair",
            installed.as_deref().unwrap_or("not installed")
        )),
    }
}

/// The width of the label column: the longest label, and at least as wide as
/// any change's kind, so the change list lines up with the table.
fn width(rows: &[(String, String)]) -> usize {
    rows.iter()
        .map(|(l, _)| l.len())
        .fold(KIND_WIDTH, usize::max)
}

fn rows(rows: &[(String, String)], width: usize) -> Vec<String> {
    rows.iter()
        .map(|(l, t)| format!("  {l:<width$}  {t}"))
        .collect()
}

fn tools(t: &ToolsReport) -> String {
    let found = if t.found.is_empty() {
        "none found".to_string()
    } else {
        ok(&t.found.join(", "))
    };
    let missing: Vec<String> = t
        .missing
        .iter()
        .map(|m| {
            if m.required {
                problem(&format!("{} is required ({})", m.command, m.hint))
            } else {
                attention(&format!("{} not found (optional)", m.command))
            }
        })
        .collect();
    if missing.is_empty() {
        found
    } else {
        format!("{found}; missing: {}", missing.join("; "))
    }
}

fn links(links: &[LinkStatus]) -> String {
    let total = links.len();
    let not_linked: Vec<&str> = links
        .iter()
        .filter(|l| l.state != LinkState::Linked)
        .map(|l| l.target.as_str())
        .collect();
    if not_linked.is_empty() {
        return ok(&format!("{total} of {total} linked"));
    }
    let sample: Vec<&str> = not_linked.iter().take(3).copied().collect();
    // A replaced link has its own to-do below (repair would not keep it linked).
    let next = if links
        .iter()
        .any(|l| matches!(l.state, LinkState::Replaced(_)))
    {
        "see below".to_string()
    } else {
        format!("run: {PROGRAM} repair")
    };
    attention(&format!(
        "{} of {total} not linked (e.g. {}); {next}",
        not_linked.len(),
        sample.join(", ")
    ))
}

/// Every link, as `~/target`, with `-> source` when the repository keeps it
/// at another path; the ones not in place marked.
fn link_list(out: &mut Outcome, links: &[LinkStatus]) {
    out.say("");
    out.say(section("Links"));
    for l in links {
        let line = if l.source == l.target {
            format!("~/{}", l.target)
        } else {
            format!("~/{} -> {}", l.target, l.source)
        };
        out.say(match l.state {
            LinkState::Linked => format!("  {line}"),
            LinkState::NotLinked => format!("  {}", attention(&format!("{line} (not linked)"))),
            LinkState::Replaced(_) => format!(
                "  {}",
                attention(&format!("{line} (replaced by a regular file)"))
            ),
        });
    }
}

/// The most changes `status` lists.
const LISTED: usize = 10;

/// The width of a change's kind, the longest being `modified`.
const KIND_WIDTH: usize = 8;

/// One change: its kind in a word, then the path.
#[must_use]
pub fn change(c: &Change) -> String {
    format!("  {}", change_row(c, KIND_WIDTH))
}

/// One change, its kind padded to `width`.
fn change_row(c: &Change, width: usize) -> String {
    let (kind, paint): (&str, fn(&str) -> String) = match c.kind {
        ChangeKind::Modified => ("modified", attention),
        ChangeKind::New => ("new", ok),
        ChangeKind::Deleted => ("deleted", problem),
        ChangeKind::Renamed => ("renamed", attention),
    };
    format!("{}  {}", paint(&format!("{kind:<width$}")), c.path)
}

/// The changes not saved yet, when there are any.
fn changes(out: &mut Outcome, s: &Source, width: usize) {
    if s.changes.is_empty() {
        return;
    }
    out.say("");
    out.say(section(&format!(
        "Not saved to {} yet (see them: {PROGRAM} diff)",
        s.remote
    )));
    out.stdout.extend(
        s.changes
            .iter()
            .take(LISTED)
            .map(|c| format!("  {}", change_row(c, width))),
    );
    if s.changes.len() > LISTED {
        out.say(format!("  ... and {} more", s.changes.len() - LISTED));
    }
}

/// The status view: the table, then the changes not saved yet and what is
/// left to do by hand, when there are any; a blank line before and after, so
/// it stands apart from the shell prompts. With `show_links`, every link too.
#[must_use]
pub fn report(report: &StatusReport, show_links: bool) -> Outcome {
    let (source, table, note, todos) = match report {
        StatusReport::DevelopmentCopy { source, live } => {
            let text = format!(
                "{}: a development copy, {}",
                source.repo.display(),
                source_state(source)
            );
            let note = format!(
                "  Live files use {}; run `{PROGRAM} status` there to see this Mac.",
                live.display()
            );
            (source, vec![("Source".into(), text)], Some(note), &[][..])
        }
        StatusReport::Machine { source, todos, .. } => {
            (source, machine_rows(report), None, todos.as_slice())
        }
    };
    let width = width(&table);
    let mut out = Outcome::lines(vec![String::new(), section("Status")]);
    out.stdout.extend(rows(&table, width));
    out.stdout.extend(note);
    if show_links && let StatusReport::Machine { links, .. } = report {
        link_list(&mut out, links);
    }
    changes(&mut out, source, width);
    if !todos.is_empty() {
        out.say("");
        out.say(section("To do by hand"));
        out.stdout
            .extend(todos.iter().map(|t| format!("  - {}", attention(&todo(t)))));
    }
    out.say("");
    out
}

/// The rows of the live checkout's (or an alternate home's) status.
fn machine_rows(report: &StatusReport) -> Vec<(String, String)> {
    let StatusReport::Machine {
        source,
        links,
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
            format!("{}: {}", source.repo.display(), source_state(source)),
        ),
        ("Links".to_string(), self::links(links)),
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

mod todo;

#[cfg(test)]
mod tests;
