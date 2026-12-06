use super::*;

const FULL: &str = r#"
[[link]]
source = "shell/zshrc"
target = ".zshrc"

[[tool]]
command = "herdr"
required = true
hint = "install it"

[[step]]
name = "Packages"
kind = "brew-bundle"
file = "Brewfile"

[[step]]
name = "Editor"
kind = "script"
run = "config/nvim/finish-setup.sh"
needs = ["Packages"]
requires = ["cc"]
watch = ["config/nvim"]

[[step]]
name = "Lazygit"
kind = "script"
run = "~/.config/lazygit/finish-setup.sh"

[[step]]
name = "SRT"
kind = "npm-global"
package = "@anthropic-ai/sandbox-runtime"
version_file = "srt/version.txt"
command = "srt"

[check]
require_readmes = true
covered = ["shell"]
brewfiles = ["Brewfile.personal"]
allow = [{ path = "claude/settings.json", reason = "absolute hook path" }]
limit = [{ files = ["claude/settings.json"], pattern = "hook", max = 1, message = "keep one" }]

[[todo]]
text = "run: herdr integration install claude"
if_command = "herdr"
unless_exists = "~/.claude/hooks/x.sh"

[watcher]
default = "3h"
"#;

#[test]
fn parses_a_full_manifest() {
    let m = Manifest::parse(FULL).unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(m.links.len(), 1);
    assert_eq!(m.steps.len(), 4);
    assert_eq!(m.steps[0].watch, vec!["Brewfile".to_string()]);
    assert_eq!(m.steps[1].watch, vec!["config/nvim".to_string()]);
    assert!(m.steps[2].watch.is_empty());
    assert_eq!(m.steps[3].watch, vec!["srt/version.txt".to_string()]);
    assert_eq!(m.watcher_default, Interval::H3);
    assert_eq!(
        m.todos[0].unless_exists.as_deref(),
        Some(".claude/hooks/x.sh")
    );
    assert!(m.check.require_readmes);
}

fn err(text: &str) -> String {
    Manifest::parse(text)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn rejects_bad_manifests() {
    assert!(err("[[link]]\nsource = \"a\"\n").contains("target"));
    let link = "[[link]]\nsource = \"a\"\ntarget = \"b\"\n";
    assert!(err(&format!("{link}{link}")).contains("duplicate target"));
    assert!(err("[[link]]\nsource = \"../a\"\ntarget = \"b\"\n").contains("source"));
    assert!(
        err(&format!(
            "{link}[[step]]\nname = \"x\"\nkind = \"script\"\n"
        ))
        .contains("missing 'run'")
    );
    assert!(
        err(&format!(
            "{link}[[step]]\nname = \"x\"\nkind = \"script\"\nrun = \"a\"\nfile = \"b\"\n"
        ))
        .contains("does not apply")
    );
    assert!(
        err(&format!(
            "{link}[[step]]\nname = \"x\"\nkind = \"script\"\nrun = \"a\"\nneeds = [\"y\"]\n"
        ))
        .contains("not an earlier step")
    );
    assert!(
        err(&format!("{link}[[step]]\nname = \"x\"\nkind = \"apt\"\n")).contains("unknown kind")
    );
    assert!(err(&format!("{link}[watcher]\ndefault = \"2h\"\n")).contains("watcher.default"));
    assert!(err(&format!("{link}surprise = 1\n")).contains("unknown field"));
}

#[test]
fn the_starter_parses_and_link_entries_append() {
    let starter = Manifest::parse(STARTER).unwrap();
    assert!(starter.links.is_empty());
    let text = format!(
        "{STARTER}{}",
        link_entry(".config/my \"app\"", ".config/my \"app\"")
    );
    let m = Manifest::parse(&text).unwrap();
    assert_eq!(m.links[0].source, ".config/my \"app\"");
}
