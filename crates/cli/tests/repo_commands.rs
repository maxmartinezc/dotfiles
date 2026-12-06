//! check, watch run, update, and init.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;

use common::{Fixture, git, stderr, stdout, write};

#[test]
fn check_passes_then_reports_problems() {
    let f = Fixture::new();
    let repo = f.repo();
    let r = repo.to_str().unwrap();
    let ok = f.run(&["check", "--repo", r]);
    assert!(ok.status.success(), "{}", stdout(&ok));
    write(&repo.join("config/stray"), "path /Users/someone/x\n");
    let bad = f.run(&["check", "--repo", r]);
    assert_eq!(bad.status.code(), Some(1));
    let out = stdout(&bad);
    assert!(
        out.contains("note: config/stray:1: mentions a /Users home path"),
        "{out}"
    );
    assert!(out.contains("config/stray: not covered"), "{out}");
}

#[test]
fn finds_the_repository_from_the_current_folder() {
    let f = Fixture::new();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_dotfiles"))
        .arg("check")
        .env("HOME", f.home())
        .env_remove("DOTFILES_REPO")
        .current_dir(f.repo().join("shell"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn watch_run_announces_each_state_once() {
    let f = Fixture::new();
    let (r, h) = (f.repo(), f.home());
    let args = [
        "watch",
        "run",
        "--dry-run",
        "--repo",
        r.to_str().unwrap(),
        "--home",
        h.to_str().unwrap(),
    ];
    assert!(stdout(&f.run(&args)).is_empty());
    write(&f.repo().join("shell/zshrc"), "export A=2\n");
    let first = f.run(&args);
    assert!(
        stdout(&first).contains("1 change not saved to"),
        "{}",
        stdout(&first)
    );
    assert!(stdout(&f.run(&args)).is_empty(), "announced twice");
}

#[test]
fn update_pulls_then_installs() {
    let f = Fixture::new();
    let origin = f.dir.path().join("origin.git");
    git(
        f.dir.path(),
        &[
            "clone",
            "-q",
            "--bare",
            f.repo().to_str().unwrap(),
            origin.to_str().unwrap(),
        ],
    );
    let live = f.dir.path().join("live");
    git(
        f.dir.path(),
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            live.to_str().unwrap(),
        ],
    );
    write(&f.repo().join("shell/zshrc"), "export A=3\n");
    git(&f.repo(), &["commit", "-qam", "change"]);
    git(
        &f.repo(),
        &["push", "-q", origin.to_str().unwrap(), "master"],
    );

    let home = f.home();
    let out = f.run(&[
        "update",
        "--home",
        home.to_str().unwrap(),
        "--repo",
        live.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    assert!(
        stdout(&out).contains("Brought in 1 change from origin."),
        "{}",
        stdout(&out)
    );
    assert_eq!(
        fs::read_to_string(home.join(".zshrc")).unwrap(),
        "export A=3\n"
    );

    write(&live.join("shell/zshrc"), "edited by an app\n");
    let dirty = f.run(&[
        "update",
        "--home",
        home.to_str().unwrap(),
        "--repo",
        live.to_str().unwrap(),
    ]);
    assert_eq!(dirty.status.code(), Some(1));
    assert!(stderr(&dirty).contains("not saved to origin yet"));
}

#[test]
fn init_clones_into_the_live_checkout_and_installs() {
    let f = Fixture::new();
    let home = f.home();
    let url = f.repo();
    let out = f.run(&[
        "init",
        url.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}{}", stdout(&out), stderr(&out));
    let live = home.canonicalize().unwrap().join(".dotfiles");
    assert_eq!(
        fs::read_link(home.join(".zshrc")).unwrap(),
        live.join("shell/zshrc")
    );
    // The live checkout stays on the default branch.
    let branch = git(&live, &["symbolic-ref", "--short", "HEAD"]);
    assert_eq!(branch.trim(), "master");
}
