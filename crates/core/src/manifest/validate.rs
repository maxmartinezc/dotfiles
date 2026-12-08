//! Turns the raw manifest into a validated one.

use std::collections::HashSet;

use super::raw::{RawCheck, RawLink, RawManifest, RawStep, RawTodo};
use super::{
    Allowed, CheckRules, Limit, Link, Manifest, ManifestError, Step, StepKind, Todo, Tool,
};
use crate::interval::Interval;
use crate::paths::{Anchored, validate_relative};

type Result<T> = std::result::Result<T, ManifestError>;

fn path(at: &str, field: &'static str, value: &str) -> Result<()> {
    validate_relative(value).map_err(|error| ManifestError::Path {
        at: at.into(),
        field,
        error,
    })
}

fn anchored(at: &str, field: &'static str, value: &str) -> Result<Anchored> {
    Anchored::parse(value).map_err(|error| ManifestError::Path {
        at: at.into(),
        field,
        error,
    })
}

fn command_name(at: &str, name: &str) -> Result<()> {
    if name.is_empty() || name.contains('/') || name.chars().any(char::is_whitespace) {
        return Err(ManifestError::NotACommand {
            at: at.into(),
            name: name.into(),
        });
    }
    Ok(())
}

pub(super) fn manifest(raw: RawManifest) -> Result<Manifest> {
    let links = links(raw.link)?;
    let tools = raw
        .tool
        .into_iter()
        .map(|t| {
            command_name("tool", &t.command)?;
            Ok(Tool {
                command: t.command,
                required: t.required,
                hint: t.hint,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let steps = steps(raw.step)?;
    let check = check(raw.check)?;
    let todos = raw.todo.into_iter().map(todo).collect::<Result<Vec<_>>>()?;
    let watcher_default = match raw.watcher.default {
        None => Interval::H1,
        Some(text) => Interval::parse(&text).ok_or(ManifestError::BadInterval(text))?,
    };
    Ok(Manifest {
        links,
        tools,
        steps,
        check,
        todos,
        watcher_default,
    })
}

fn links(raw: Vec<RawLink>) -> Result<Vec<Link>> {
    let mut seen = HashSet::new();
    raw.into_iter()
        .enumerate()
        .map(|(i, l)| {
            let at = format!("link {}", i + 1);
            path(&at, "source", &l.source)?;
            path(&at, "target", &l.target)?;
            if !seen.insert(l.target.clone()) {
                return Err(ManifestError::DuplicateTarget {
                    at,
                    target: l.target,
                });
            }
            Ok(Link {
                source: l.source,
                target: l.target,
            })
        })
        .collect()
}

fn steps(raw: Vec<RawStep>) -> Result<Vec<Step>> {
    let mut steps: Vec<Step> = Vec::new();
    for s in raw {
        if s.name.trim().is_empty() {
            return Err(ManifestError::Empty("step name"));
        }
        if steps.iter().any(|x| x.name == s.name) {
            return Err(ManifestError::DuplicateStep(s.name));
        }
        if let Some(need) = s
            .needs
            .iter()
            .find(|n| !steps.iter().any(|x| &x.name == *n))
        {
            return Err(ManifestError::UnknownNeed {
                step: s.name.clone(),
                need: need.clone(),
            });
        }
        let at = format!("step '{}'", s.name);
        for c in &s.requires {
            command_name(&at, c)?;
        }
        let (kind, default_watch) = step_kind(&s, &at)?;
        let watch = s.watch.clone().unwrap_or(default_watch);
        for w in &watch {
            path(&at, "watch", w)?;
        }
        steps.push(Step {
            name: s.name,
            kind,
            needs: s.needs,
            requires: s.requires,
            watch,
        });
    }
    Ok(steps)
}

fn only(s: &RawStep, allowed: &[&str]) -> Result<()> {
    let fields = [
        ("file", s.file.is_some()),
        ("run", s.run.is_some()),
        ("package", s.package.is_some()),
        ("version_file", s.version_file.is_some()),
        ("command", s.command.is_some()),
    ];
    match fields
        .into_iter()
        .find(|(n, set)| *set && !allowed.contains(n))
    {
        Some((field, _)) => Err(ManifestError::NotForKind {
            step: s.name.clone(),
            field,
            kind: s.kind.clone(),
        }),
        None => Ok(()),
    }
}

fn required(s: &RawStep, value: Option<&String>, field: &'static str) -> Result<String> {
    value.cloned().ok_or_else(|| ManifestError::Missing {
        step: s.name.clone(),
        field,
    })
}

fn step_kind(s: &RawStep, at: &str) -> Result<(StepKind, Vec<String>)> {
    match s.kind.as_str() {
        "brew-bundle" => {
            only(s, &["file"])?;
            let file = required(s, s.file.as_ref(), "file")?;
            path(at, "file", &file)?;
            Ok((StepKind::BrewBundle { file: file.clone() }, vec![file]))
        }
        "script" => {
            only(s, &["run"])?;
            let text = required(s, s.run.as_ref(), "run")?;
            let run = anchored(at, "run", &text)?;
            let watch = match &run {
                Anchored::Repo(p) => vec![p.clone()],
                Anchored::Home(_) => Vec::new(),
            };
            Ok((StepKind::Script { run }, watch))
        }
        "npm-global" => {
            only(s, &["package", "version_file", "command"])?;
            let package = required(s, s.package.as_ref(), "package")?;
            let version_file = required(s, s.version_file.as_ref(), "version_file")?;
            path(at, "version_file", &version_file)?;
            if let Some(c) = &s.command {
                command_name(at, c)?;
            }
            let watch = vec![version_file.clone()];
            let kind = StepKind::NpmGlobal {
                package,
                version_file,
                command: s.command.clone(),
            };
            Ok((kind, watch))
        }
        other => Err(ManifestError::UnknownKind {
            step: s.name.clone(),
            kind: other.into(),
        }),
    }
}

fn check(raw: RawCheck) -> Result<CheckRules> {
    for p in &raw.covered {
        path("check", "covered", p)?;
    }
    for p in &raw.brewfiles {
        path("check", "brewfiles", p)?;
    }
    let allow_machine_paths = raw
        .allow
        .into_iter()
        .map(|a| {
            path("check.allow", "path", &a.path)?;
            if a.reason.trim().is_empty() {
                return Err(ManifestError::NoReason(a.path));
            }
            Ok(Allowed {
                path: a.path,
                reason: a.reason,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let limits = raw
        .limit
        .into_iter()
        .map(|l| {
            if l.pattern.is_empty() {
                return Err(ManifestError::EmptyPattern);
            }
            for f in &l.files {
                path("check.limit", "files", f)?;
            }
            Ok(Limit {
                files: l.files,
                pattern: l.pattern,
                max: l.max,
                message: l.message,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(CheckRules {
        require_readmes: raw.require_readmes,
        covered: raw.covered,
        brewfiles: raw.brewfiles,
        allow_machine_paths,
        limits,
    })
}

fn todo(raw: RawTodo) -> Result<Todo> {
    if raw.text.trim().is_empty() {
        return Err(ManifestError::Empty("todo text"));
    }
    let at = format!("todo '{}'", raw.text);
    if let Some(c) = &raw.if_command {
        command_name(&at, c)?;
    }
    let unless_exists = match &raw.unless_exists {
        None => None,
        Some(p) => match anchored(&at, "unless_exists", p)? {
            Anchored::Home(rest) => Some(rest),
            Anchored::Repo(_) => return Err(ManifestError::NotUnderHome(raw.text)),
        },
    };
    if let Some(t) = &raw.if_linked_now {
        path(&at, "if_linked_now", t)?;
    }
    Ok(Todo {
        text: raw.text,
        if_command: raw.if_command,
        unless_exists,
        if_linked_now: raw.if_linked_now,
    })
}
