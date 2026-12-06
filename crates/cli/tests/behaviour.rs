//! Pins behaviour across commands: update's merge rules, the watcher on an
//! alternate home, status, dry runs, and usage errors.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;

use common::{Fixture, git, output, stderr, stdout, write};

#[test]
fn update_merges_local_commits_and_aborts_on_conflict() {
    let f = Fixture::new();
    let (origin, live) = f.origin_and_live();
    // A local commit on another file merges cleanly.
    write(&live.join("config/app/settings"), "x=2\n");
    git(&live, &["commit", "-qam", "local"]);
    f.push_change(&origin, "shell/zshrc", "export A=4\n");
    let out = f.run_on(&live, &["update"]);
    assert!(out.status.success(), "{}", output(&out));
    assert!(
        stdout(&out).contains("Merged origin/master into the current branch."),
        "{}",
        output(&out)
    );
    assert_eq!(
        fs::read_to_string(f.home().join(".zshrc")).unwrap(),
        "export A=4\n"
    );

    // Nothing new: up to date.
    let again = f.run_on(&live, &["update"]);
    assert!(
        stdout(&again).contains("Already up to date with origin/master."),
        "{}",
        output(&again)
    );

    // A local edit of the same line conflicts: refused, merge aborted.
    write(&live.join("shell/zshrc"), "export A=local\n");
    git(&live, &["commit", "-qam", "local edit"]);
    f.push_change(&origin, "shell/zshrc", "export A=5\n");
    let conflict = f.run_on(&live, &["update"]);
    assert_eq!(conflict.status.code(), Some(1), "{}", output(&conflict));
    assert!(
        stderr(&conflict).contains("conflicts with local commits"),
        "{}",
        output(&conflict)
    );
    assert!(
        git(&live, &["status", "--porcelain"]).is_empty(),
        "merge not aborted"
    );
    assert_eq!(
        fs::read_to_string(live.join("shell/zshrc")).unwrap(),
        "export A=local\n"
    );
}

#[test]
fn update_refuses_a_folder_that_is_not_a_repository() {
    let f = Fixture::new();
    let plain = f.dir.path().join("plain");
    write(&plain.join("dotfiles.toml"), common::MANIFEST);
    let out = f.run_on(&plain, &["update"]);
    assert_eq!(out.status.code(), Some(1), "{}", output(&out));
    assert!(
        stderr(&out).contains("is not a Git working tree"),
        "{}",
        output(&out)
    );
}

#[test]
fn watch_writes_the_agent_on_an_alternate_home_and_turns_off() {
    let f = Fixture::new();
    let plist = f
        .home()
        .join("Library/LaunchAgents/local.dotfiles.watcher.plist");
    let legacy = f
        .home()
        .join("Library/LaunchAgents/com.dotfiles.repo-watch.plist");
    write(&legacy, "<plist/>");

    let status = f.run_home(&["watch"]);
    assert!(
        stdout(&status).contains("no saved choice, so install uses every 1h (not installed)"),
        "{}",
        output(&status)
    );

    let dry = f.run_home(&["watch", "3h", "--dry-run"]);
    assert!(stdout(&dry).contains("would install"), "{}", output(&dry));
    assert!(
        stdout(&dry).contains("would remove the old agent com.dotfiles.repo-watch"),
        "{}",
        output(&dry)
    );
    assert!(!plist.exists() && legacy.exists());

    let on = f.run_home(&["watch", "3h"]);
    assert!(on.status.success(), "{}", output(&on));
    assert!(
        stdout(&on).contains("Watcher plist written but not loaded for alternate home"),
        "{}",
        output(&on)
    );
    assert!(!legacy.exists());
    let text = fs::read_to_string(&plist).unwrap();
    assert!(text.contains("<integer>10800</integer>"), "{text}");
    assert!(
        text.contains(
            &f.repo()
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        ),
        "{text}"
    );
    assert!(stdout(&f.run_home(&["watch", "status"])).contains("every 3h (installed)"));

    let again = f.run_home(&["watch", "3h"]);
    assert!(
        stdout(&again).contains("Watcher already installed: every 3h"),
        "{}",
        output(&again)
    );

    let off = f.run_home(&["watch", "off"]);
    assert!(off.status.success(), "{}", output(&off));
    assert!(!plist.exists());
    assert!(stdout(&f.run_home(&["watch", "status"])).contains("turned off (not installed)"));
}

#[test]
fn install_keeps_the_watcher_off_once_turned_off() {
    let f = Fixture::new();
    let plist = f
        .home()
        .join("Library/LaunchAgents/local.dotfiles.watcher.plist");
    let out = f.run_home(&["install", "--no-watcher"]);
    assert!(out.status.success(), "{}", output(&out));
    assert!(!plist.exists());
    let again = f.run_home(&["install"]);
    assert!(again.status.success(), "{}", output(&again));
    assert!(
        stdout(&again).contains("Watcher: disabled earlier"),
        "{}",
        output(&again)
    );
    assert!(!plist.exists());
}

#[test]
fn status_reports_links_before_and_after_install() {
    let f = Fixture::new();
    let before = f.run_home(&["status"]);
    assert_eq!(before.status.code(), Some(1), "{}", output(&before));
    assert!(
        stdout(&before).contains("2 of 2 not linked (e.g. .zshrc, .config/app)"),
        "{}",
        output(&before)
    );
    assert!(f.run_home(&["install"]).status.success());
    let after = f.run_home(&["status"]);
    assert!(after.status.success(), "{}", output(&after));
    assert!(
        stdout(&after).contains("2 of 2 linked"),
        "{}",
        output(&after)
    );
    assert!(
        stdout(&after).contains("every 1h (installed)"),
        "{}",
        output(&after)
    );
}

#[test]
fn a_dry_run_changes_nothing() {
    let f = Fixture::new();
    let out = f.run_home(&["install", "--dry-run"]);
    assert!(out.status.success(), "{}", output(&out));
    assert!(
        stdout(&out).contains("Dry run: 2 to link, 0 to repoint, 0 to back up and link, 0 already linked. Nothing was changed."),
        "{}",
        output(&out)
    );
    assert!(
        fs::read_dir(f.home()).unwrap().next().is_none(),
        "home changed"
    );
}

#[test]
fn usage_mistakes_exit_2() {
    let f = Fixture::new();
    for args in [
        &["frob"][..],
        &["install", "--deps"],
        &["watch", "2h"],
        &["init"],
        &["--dry-run"],
    ] {
        let out = f.run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", output(&out));
        assert!(
            stderr(&out).starts_with("dotfiles: error: "),
            "{args:?}: {}",
            output(&out)
        );
    }
    let help = f.run(&["help"]);
    assert!(help.status.success() && stdout(&help).starts_with("Usage: dotfiles <command>"));
}

#[test]
fn a_closed_output_ends_quietly_instead_of_panicking() {
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_dotfiles"))
        .arg("help")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("panicked"), "{err}");
}
