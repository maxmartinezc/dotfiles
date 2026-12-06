//! install, status, and the live-checkout guard, on a scratch home.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::{Fixture, stderr, stdout, write};

#[test]
fn installs_backs_up_and_repeats_cleanly() {
    let f = Fixture::new();
    write(&f.home().join(".zshrc"), "old\n");

    let dry = f.run_home(&["install", "--dry-run"]);
    assert!(dry.status.success(), "{}", stderr(&dry));
    assert!(
        stdout(&dry).contains("1 to link, 0 to repoint, 1 to back up and link, 0 already linked")
    );
    assert!(
        fs::symlink_metadata(f.home().join(".config/app")).is_err(),
        "dry run changed files"
    );

    let first = f.run_home(&["install"]);
    assert!(
        first.status.success(),
        "{}{}",
        stdout(&first),
        stderr(&first)
    );
    let out = stdout(&first);
    assert!(out.contains("Original files saved in:"), "{out}");
    assert!(out.contains("2 of 2 linked"), "{out}");
    let zshrc = f.home().join(".zshrc");
    assert_eq!(
        fs::read_link(&zshrc).unwrap(),
        f.root().join("repo/shell/zshrc")
    );
    let backups: Vec<_> = fs::read_dir(f.home().join(".dotfiles-backup"))
        .unwrap()
        .collect();
    assert_eq!(backups.len(), 1);
    let saved = backups[0].as_ref().unwrap().path().join(".zshrc");
    assert_eq!(fs::read_to_string(saved).unwrap(), "old\n");
    assert!(
        f.home()
            .join("Library/LaunchAgents/local.dotfiles.watcher.plist")
            .is_file()
    );

    let again = f.run_home(&["install"]);
    assert!(again.status.success());
    assert_eq!(stdout(&again).matches("Already linked").count(), 2);

    let status = f.run_home(&["status"]);
    assert!(status.status.success(), "{}", stdout(&status));
}

#[test]
fn repoints_links_into_another_checkout_without_backup() {
    let f = Fixture::new();
    let other = f.dir.path().join("old-clone");
    write(&other.join("dotfiles.toml"), "");
    write(&other.join("shell/zshrc"), "");
    std::os::unix::fs::symlink(other.join("shell/zshrc"), f.home().join(".zshrc")).unwrap();
    let out = f.run_home(&["install"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("Repoint:"));
    assert!(!f.home().join(".dotfiles-backup").exists());
}

#[test]
fn rolls_back_when_a_link_fails() {
    let f = Fixture::new();
    write(&f.home().join(".zshrc"), "old\n");
    let locked = f.home().join(".config");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

    let out = f.run_home(&["install"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    assert!(stderr(&out).contains("rolled back"), "{}", stderr(&out));
    let zshrc = f.home().join(".zshrc");
    assert!(
        !fs::symlink_metadata(&zshrc)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(zshrc).unwrap(), "old\n");
}

#[test]
fn refuses_a_real_install_outside_the_live_checkout() {
    let f = Fixture::new();
    let repo = f.repo();
    let out = f.run(&["install", "--repo", repo.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("must run on the live checkout"),
        "{}",
        stderr(&out)
    );
    assert!(fs::symlink_metadata(f.home().join(".zshrc")).is_err());
}

#[test]
fn stops_on_a_broken_manifest() {
    let f = Fixture::new();
    write(
        &f.repo().join("dotfiles.toml"),
        "[[link]]\nsource = \"../x\"\ntarget = \"y\"\n",
    );
    let out = f.run_home(&["install", "--dry-run"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("dotfiles.toml: link 1 source"),
        "{}",
        stderr(&out)
    );
}
