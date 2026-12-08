use super::*;
use crate::interval::Interval;
use crate::link_plan::TargetState;
use crate::watcher::AgentState;

const MANIFEST: &str = r#"
[[link]]
source = "a"
target = ".a"

[[todo]]
text = "run: herdr integration install claude"
if_command = "herdr"
unless_exists = "~/.claude/hook.sh"

[[todo]]
text = "open the iTerm profile"
if_linked_now = ".iterm"
"#;

fn source(dirty: usize) -> Source {
    Source {
        repo: "/r".into(),
        branch: Some("main".into()),
        changes: (0..dirty)
            .map(|i| Change::new(" M", &format!("f{i}")))
            .collect(),
        default_branch: "main".into(),
        remote: "me/dots".into(),
    }
}

#[test]
fn lists_the_todos_that_apply() {
    let m = Manifest::parse(MANIFEST).unwrap();
    let facts = RunFacts {
        linked_now: vec![".iterm".into()],
        watch_changed: true,
    };
    let all = todos(&m, &source(2), &facts, |_| true, |_| false);
    assert_eq!(
        all,
        vec![
            ManualTodo::Save { changes: 2 },
            ManualTodo::Manifest("run: herdr integration install claude".into()),
            ManualTodo::Manifest("open the iTerm profile".into()),
            ManualTodo::AllowWatcher,
            ManualTodo::FreshSessions,
        ]
    );
    let none = todos(&m, &source(0), &RunFacts::default(), |_| false, |_| true);
    assert!(none.is_empty());
}

#[test]
fn counts_problems() {
    let watcher = WatcherState {
        preference: None,
        default: Interval::H1,
        agent: AgentState::NotLoaded,
    };
    let report = StatusReport::Machine {
        source: source(0),
        links: vec![
            LinkStatus {
                target: ".a".into(),
                source: "a".into(),
                state: LinkState::NotLinked,
            },
            LinkStatus {
                target: ".b".into(),
                source: "b".into(),
                state: LinkState::Linked,
            },
        ],
        tools: None,
        steps: Some(vec![StepStatus {
            name: "P".into(),
            state: StepState::Brew {
                file: "Brewfile".into(),
                state: BrewState::NotSatisfied,
            },
        }]),
        watcher,
        todos: Vec::new(),
    };
    assert_eq!(report.problems(), 3);
    let dev = StatusReport::DevelopmentCopy {
        source: source(1),
        live: "/h/.dotfiles".into(),
    };
    assert_eq!(dev.problems(), 0);
}

#[test]
fn a_replaced_link_asks_to_link_its_folder() {
    let link = |target: &str, state| LinkStatus {
        target: target.into(),
        source: target.into(),
        state,
    };
    let todos = replaced(&[
        link(".app/prefs.json", LinkState::Replaced(Replaced::Differs)),
        link(".zshrc", LinkState::Replaced(Replaced::Same)),
        link(".gone", LinkState::NotLinked),
    ]);
    assert_eq!(
        todos,
        vec![
            ManualTodo::Replaced {
                target: ".app/prefs.json".into(),
                source: ".app/prefs.json".into(),
                how: Replaced::Differs,
            },
            ManualTodo::Replaced {
                target: ".zshrc".into(),
                source: ".zshrc".into(),
                how: Replaced::Same,
            },
        ]
    );
    assert_eq!(folder_to_link(".app/prefs.json"), Some(".app"));
    assert_eq!(folder_to_link(".zshrc"), None);
}

#[test]
fn a_link_state_compares_only_a_regular_file() {
    let link = |resolves_to_source| TargetState::Link {
        dest: "x".into(),
        resolves_to_source,
        into_checkout: false,
    };
    let never = || unreachable!("only a regular file is compared");
    assert_eq!(LinkState::of(&link(true), never), LinkState::Linked);
    assert_eq!(LinkState::of(&link(false), never), LinkState::NotLinked);
    assert_eq!(
        LinkState::of(&TargetState::Missing, never),
        LinkState::NotLinked
    );
    assert_eq!(
        LinkState::of(&TargetState::Other, || Replaced::Same),
        LinkState::Replaced(Replaced::Same)
    );
}
