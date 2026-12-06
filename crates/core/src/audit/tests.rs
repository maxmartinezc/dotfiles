use super::*;

fn file(path: &str, text: &str) -> RepoFile {
    RepoFile {
        path: path.into(),
        text: Some(text.into()),
    }
}

const MANIFEST: &str = r#"
[[link]]
source = "shell/zshrc"
target = ".zshrc"

[[step]]
name = "Packages"
kind = "brew-bundle"
file = "Brewfile"

[check]
require_readmes = true
covered = ["shell"]
allow = [{ path = "allowed.json", reason = "tool writes it" }]
limit = [{ files = ["hooks.json"], pattern = "hook-x", max = 1, message = "keep one" }]
"#;

fn run(files: &[RepoFile]) -> Vec<Finding> {
    let m = Manifest::parse(MANIFEST).unwrap_or_else(|e| unreachable!("{e}"));
    audit(Ok(&m), files, |s| files.iter().any(|f| f.path == s))
}

fn has(found: &[Finding], path: &str, line: Option<usize>, kind: &FindingKind) -> bool {
    found
        .iter()
        .any(|f| f.path == path && f.line == line && &f.kind == kind)
}

#[test]
fn clean_repository_passes() {
    let files = [
        file("README.md", "x"),
        file("shell/README.md", "x"),
        file("shell/zshrc", "export A=~/x"),
        file("Brewfile", "# c\nbrew \"x\"\n\ncask \"y\"\n"),
        file("allowed.json", "/Users/someone/x"),
    ];
    assert!(run(&files).is_empty(), "{:?}", run(&files));
}

#[test]
fn reports_each_rule() {
    let files = [
        file("README.md", "x"),
        file("shell/stray", "token sk-abcdefghijklmnopqrstuvwxyz"),
        file(".env", ""),
        file("notes.txt", "see /Users/someone/x"),
        file("Brewfile", "mas \"x\"\n"),
        file("hooks.json", "hook-x hook-x"),
    ];
    let f = run(&files);
    assert!(has(&f, "shell/zshrc", None, &FindingKind::MissingSource));
    assert!(has(&f, ".env", None, &FindingKind::SensitiveName));
    assert!(has(
        &f,
        "shell/stray",
        Some(1),
        &FindingKind::Token("API key (sk-)")
    ));
    assert!(has(&f, "notes.txt", Some(1), &FindingKind::MachinePath));
    assert!(has(&f, "shell", None, &FindingKind::NoReadme));
    assert!(has(&f, "shell/stray", None, &FindingKind::NotCovered));
    assert!(has(&f, "Brewfile", Some(1), &FindingKind::BrewfileLine));
    let over = FindingKind::OverLimit {
        pattern: "hook-x".into(),
        count: 2,
        max: 1,
        advice: "keep one".into(),
    };
    assert!(has(&f, "hooks.json", None, &over));
}

#[test]
fn reports_a_broken_manifest() {
    let f = audit(Err(&ManifestError::Syntax("bad".into())), &[], |_| true);
    assert_eq!(
        f,
        vec![Finding::file(
            "",
            FindingKind::InvalidManifest(ManifestError::Syntax("bad".into()))
        )]
    );
}

#[test]
fn home_paths_are_notes_and_link_does_not_screen_them() {
    let files = [
        file("hooks.json", "/Users/someone/x"),
        file("tokenrc", "ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
    ];
    let found = super::screen(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(!found[0].kind.is_note());
    assert!(FindingKind::MachinePath.is_note());
    assert!(!FindingKind::SensitiveName.is_note());
}
