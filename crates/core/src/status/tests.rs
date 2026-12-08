use super::*;
use crate::interval::Interval;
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
            ManualTodo::Save {
                changes: 2,
                remote: "me/dots".into()
            },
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
                linked: false,
                replaced: None,
            },
            LinkStatus {
                target: ".b".into(),
                source: "b".into(),
                linked: true,
                replaced: None,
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
    let link = |target: &str, replaced| LinkStatus {
        target: target.into(),
        source: target.into(),
        linked: false,
        replaced,
    };
    let todos = replaced(&[
        link(".app/prefs.json", Some(Replaced::Differs)),
        link(".zshrc", Some(Replaced::Same)),
        link(".gone", None),
    ]);
    assert_eq!(
        todos,
        vec![
            ManualTodo::Replaced {
                target: ".app/prefs.json".into(),
                source: ".app/prefs.json".into(),
                how: Replaced::Differs,
                folder: Some(".app".into()),
            },
            ManualTodo::Replaced {
                target: ".zshrc".into(),
                source: ".zshrc".into(),
                how: Replaced::Same,
                folder: None,
            },
        ]
    );
}
