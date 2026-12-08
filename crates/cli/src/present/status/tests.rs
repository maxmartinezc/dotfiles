use std::path::PathBuf;

use dotfiles_core::changes::{Change, ChangeKind};
use dotfiles_core::interval::Interval;
use dotfiles_core::status::{
    BrewState, LinkStatus, ManualTodo, Replaced, Source, StatusReport, StepState, StepStatus,
};
use dotfiles_core::watcher::{AgentState, WatcherState};

use super::report;
use crate::present::style::{Look, attention, ok, section};

fn machine(changes: Vec<Change>) -> StatusReport {
    let todos = if changes.is_empty() {
        Vec::new()
    } else {
        vec![ManualTodo::Save {
            changes: changes.len(),
            remote: "me/my-dotfiles".into(),
        }]
    };
    StatusReport::Machine {
        source: Source {
            repo: PathBuf::from("/Users/me/.dotfiles"),
            branch: Some("master".into()),
            default_branch: "master".into(),
            changes,
            remote: "me/my-dotfiles".into(),
        },
        links: vec![
            LinkStatus {
                target: ".zshrc".into(),
                source: "shell/zshrc".into(),
                linked: true,
                replaced: None,
            },
            LinkStatus {
                target: ".config/app".into(),
                source: ".config/app".into(),
                linked: true,
                replaced: None,
            },
        ],
        tools: None,
        steps: Some(vec![StepStatus {
            name: "Homebrew packages".into(),
            state: StepState::Brew {
                file: "Brewfile".into(),
                state: BrewState::Satisfied,
            },
        }]),
        watcher: WatcherState {
            preference: None,
            default: Interval::H1,
            agent: AgentState::Loaded,
        },
        todos,
    }
}

/// The lines as they print to a pipe, with `/Users/me` as home.
fn shown(lines: &[String]) -> Vec<String> {
    let look = Look {
        home: Some("/Users/me".into()),
        ..Look::default()
    };
    lines.iter().map(|l| look.render(l, false)).collect()
}

fn change(kind: ChangeKind, path: &str) -> Change {
    Change {
        kind,
        path: path.into(),
    }
}

#[test]
fn says_each_thing_once_in_aligned_sections() {
    let out = report(
        &machine(vec![
            change(ChangeKind::New, "a.json"),
            change(ChangeKind::Modified, "dotfiles.toml"),
        ]),
        false,
    );
    let wanted = [
        "",
        "── Status ──────────────────────────────────────────────────",
        "  Source             ~/.dotfiles: 2 changes not saved yet",
        "  Links              2 of 2 linked",
        "  Homebrew packages  Brewfile satisfied",
        "  Watcher            no saved choice, so repair uses every 1h (installed and loaded)",
        "",
        "── Not saved to me/my-dotfiles yet (see them: dotfiles diff) ──",
        "  new                a.json",
        "  modified           dotfiles.toml",
        "",
        "── To do by hand ───────────────────────────────────────────",
        "  - save the 2 changes with dotfiles sync, or throw them away with dotfiles discard",
        "",
    ];
    assert_eq!(shown(&out.stdout), wanted);
}

#[test]
fn marks_what_is_fine_and_what_needs_attention() {
    let out = report(&machine(vec![change(ChangeKind::New, "a.json")]), false);
    let all = out.stdout.join("\n");
    assert!(all.contains(&section("Status")), "{all}");
    assert!(all.contains(&ok("2 of 2 linked")), "{all}");
    assert!(all.contains(&attention("1 change not saved yet")), "{all}");
    assert!(all.contains(&ok(&format!("{:<17}", "new"))), "{all}");
}

#[test]
fn up_to_date_has_no_list_or_to_do() {
    let out = report(&machine(Vec::new()), false);
    let text = shown(&out.stdout);
    assert!(
        text[2] == "  Source             ~/.dotfiles: up to date with me/my-dotfiles",
        "{text:?}"
    );
    assert_eq!(text.len(), 7, "{text:?}");
}

#[test]
fn lists_every_link_on_request_marking_the_missing_ones() {
    let mut report = machine(Vec::new());
    if let StatusReport::Machine { links, .. } = &mut report {
        links[1].linked = false;
    }
    let text = shown(&super::report(&report, true).stdout);
    let at = text
        .iter()
        .position(|l| l.starts_with("── Links "))
        .unwrap();
    assert_eq!(
        text[at + 1..at + 3],
        ["  ~/.zshrc -> shell/zshrc", "  ~/.config/app (not linked)",],
        "{text:?}"
    );
    assert!(
        text.contains(
            &"  Links              1 of 2 not linked (e.g. .config/app); run: dotfiles repair"
                .to_string()
        ),
        "{text:?}"
    );
    let plain = shown(&super::report(&report, false).stdout);
    assert!(
        !plain.iter().any(|l| l.starts_with("── Links ")),
        "{plain:?}"
    );
}

#[test]
fn a_replaced_link_points_to_its_folder_not_to_repair() {
    let mut report = machine(Vec::new());
    if let StatusReport::Machine { links, todos, .. } = &mut report {
        links[1].linked = false;
        links[1].replaced = Some(Replaced::Differs);
        *todos = dotfiles_core::status::replaced(links);
    }
    let text = shown(&super::report(&report, true).stdout);
    assert!(
        text.contains(
            &"  Links              1 of 2 not linked (e.g. .config/app); see below".to_string()
        ),
        "{text:?}"
    );
    assert!(
        text.contains(&"  ~/.config/app (replaced by a regular file)".to_string()),
        "{text:?}"
    );
    assert!(
        text.contains(
            &"  - ~/.config/app is no longer a link: an app replaced it with a regular file that \
              differs from the repository's. Link its folder instead, which keeps yours and \
              survives the app's saves (if the folder is only that app's): dotfiles link ~/.config"
                .to_string()
        ),
        "{text:?}"
    );
}
