//! `sync`: save this Mac's changes to the repository and bring in what is new
//! there, in one go after one confirmation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Fixture, git, link, log, output, start, stderr, stdout, write};

/// A clone of `origin`: an edit made elsewhere (GitHub's website, another Mac).
fn other_mac(f: &Fixture, origin: &Path) -> PathBuf {
    let other = f.dir.path().join("other");
    git(
        f.dir.path(),
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    other
}

/// Commits `text` into `file` on the other Mac and pushes it.
fn push_from(other: &Path, file: &str, text: &str, message: &str) {
    git(other, &["pull", "-q", "--no-rebase"]);
    write(&other.join(file), text);
    git(other, &["add", file]);
    git(other, &["commit", "-qm", message]);
    git(other, &["push", "-q", "origin", "HEAD:master"]);
}

fn sync(f: &Fixture, input: &str) -> std::process::Output {
    let home = f.home();
    f.run_with_input(&["sync", "--home", home.to_str().unwrap()], input)
}

/// `init`, then `.zshrc` linked and pushed.
fn linked_and_pushed(f: &Fixture) -> (PathBuf, PathBuf) {
    let (origin, live) = start(f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    assert!(link(f, &[&home.join(".zshrc")], &[]).status.success());
    let first = sync(f, "y\n");
    assert!(first.status.success(), "{}", output(&first));
    (origin, live)
}

#[test]
fn sync_commits_brings_in_and_pushes_after_one_yes() {
    let f = Fixture::new();
    let (origin, live) = linked_and_pushed(&f);
    let other = other_mac(&f, &origin);
    push_from(&other, "notes", "from the other Mac\n", "Add notes");
    write(&f.home().join(".zshrc"), "export A=2\n");

    let declined = sync(&f, "n\n");
    assert!(declined.status.success(), "{}", output(&declined));
    let text = stdout(&declined);
    for expected in [
        "To save to my-dotfiles (1 change):\n  modified  .zshrc",
        "In my-dotfiles but not on this Mac yet (1 change), to bring in and set up:\n  new       notes",
        "Go ahead? [y/N]",
        "Nothing was changed.",
    ] {
        assert!(text.contains(expected), "{expected:?} in {text}");
    }
    assert!(!git(&live, &["status", "--porcelain"]).is_empty());
    assert!(log(&origin).starts_with("Add notes\n"), "{}", log(&origin));

    let done = sync(&f, "y\n\n");
    assert!(done.status.success(), "{}", output(&done));
    let text = stdout(&done);
    assert!(
        text.contains("Describe the change [Update .zshrc]:"),
        "{text}"
    );
    assert!(text.starts_with("\n── Sync ──"), "{text}");
    assert!(
        text.contains("Saved 1 change to my-dotfiles.\nmy-dotfiles is up to date.\n"),
        "{text}"
    );
    assert!(text.ends_with("up to date.\n\n"), "{text}");
    assert!(log(&origin).contains("Update .zshrc\n"), "{}", log(&origin));
    assert_eq!(
        fs::read_to_string(live.join("notes")).unwrap(),
        "from the other Mac\n"
    );
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    assert_eq!(
        git(&live, &["rev-parse", "HEAD"]),
        git(&origin, &["rev-parse", "master"])
    );

    let nothing = sync(&f, "");
    assert!(
        stdout(&nothing).contains("Nothing to sync: my-dotfiles is up to date."),
        "{}",
        output(&nothing)
    );
}

#[test]
fn sync_takes_your_message_and_pushes_unpushed_commits() {
    let f = Fixture::new();
    let (origin, _) = linked_and_pushed(&f);
    write(&f.home().join(".zshrc"), "export A=3\n");
    let done = sync(&f, "y\nTry a new prompt\n");
    assert!(done.status.success(), "{}", output(&done));
    assert!(
        log(&origin).starts_with("Try a new prompt\n"),
        "{}",
        log(&origin)
    );
    assert!(stdout(&done).contains("my-dotfiles is up to date."));
}

#[test]
fn sync_refuses_to_commit_a_secret() {
    let f = Fixture::new();
    let (origin, live) = linked_and_pushed(&f);
    write(
        &f.home().join(".zshrc"),
        "export TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789\n",
    );
    let out = sync(&f, "y\n\n");
    assert_eq!(out.status.code(), Some(2), "{}", output(&out));
    assert!(
        stderr(&out).contains("must never be saved"),
        "{}",
        output(&out)
    );
    assert!(!git(&live, &["status", "--porcelain"]).is_empty());
    assert!(!log(&origin).contains("Update .zshrc"), "{}", log(&origin));
}

#[test]
fn sync_stops_on_a_conflict_and_pushes_nothing() {
    let f = Fixture::new();
    let (origin, live) = linked_and_pushed(&f);
    let other = other_mac(&f, &origin);
    push_from(
        &other,
        ".zshrc",
        "export A=from-other\n",
        "Change A elsewhere",
    );
    write(&f.home().join(".zshrc"), "export A=from-here\n");
    let out = sync(&f, "y\n\n");
    assert_eq!(out.status.code(), Some(1), "{}", output(&out));
    assert!(
        stderr(&out).contains(".zshrc changed both on this Mac and in my-dotfiles"),
        "{}",
        output(&out)
    );
    assert!(
        log(&origin).starts_with("Change A elsewhere\n"),
        "{}",
        log(&origin)
    );
    // The local commit stays; the merge was undone.
    assert!(log(&live).starts_with("Update .zshrc\n"), "{}", log(&live));
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
}
