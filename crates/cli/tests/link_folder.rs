//! Linking a folder that holds linked files: for files that apps save by
//! replacing them, which breaks a link to the file itself. Also what `status`
//! and `repair` say about such a file.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use common::{Fixture, git, link, output, start, stderr, stdout, write};

/// A home with `~/.app/prefs.json` linked, then saved by an app that writes a
/// new file over its link: `old` in the repository, `new` in home. Returns the
/// live checkout and the file.
fn replaced_by_an_app(f: &Fixture, old: &str, new: &str) -> (PathBuf, PathBuf) {
    let (_, live) = start(f);
    let prefs = f.home().join(".app/prefs.json");
    write(&prefs, old);
    assert!(link(f, &[&prefs], &[]).status.success());
    fs::remove_file(&prefs).unwrap();
    write(&prefs, new);
    (live, prefs)
}

/// The one backup folder's copy of `rel`.
fn backed_up(f: &Fixture, rel: &str) -> String {
    let backups: Vec<_> = fs::read_dir(f.home().join(".dotfiles-backup"))
        .unwrap()
        .collect();
    assert_eq!(backups.len(), 1);
    fs::read_to_string(backups[0].as_ref().unwrap().path().join(rel)).unwrap()
}

/// Runs dotfiles on the live checkout with the scratch home.
fn on_live(f: &Fixture, live: &Path, args: &[&str]) -> Output {
    let home = f.home();
    let mut all = args.to_vec();
    all.extend([
        "--home",
        home.to_str().unwrap(),
        "--repo",
        live.to_str().unwrap(),
    ]);
    f.run(&all)
}

#[test]
fn the_dry_run_says_which_copy_a_folder_keeps() {
    let f = Fixture::new();
    replaced_by_an_app(&f, "a\n", "b\n");
    let folder = f.home().join(".app");
    let dry = link(&f, &[&folder], &["--dry-run"]);
    assert!(dry.status.success(), "{}", output(&dry));
    assert!(
        stdout(&dry).contains(
            "Takes in ~/.app/prefs.json: it was replaced by a regular file that differs: \
             yours is kept, the repository's older copy goes to the backup"
        ),
        "{}",
        output(&dry)
    );
    assert!(!folder.is_symlink(), "the dry run changed something");
}

#[test]
fn a_folder_takes_in_a_file_an_app_replaced_keeping_the_newer_one() {
    let f = Fixture::new();
    let (live, _) = replaced_by_an_app(&f, "a\n", "b\n");
    let folder = f.home().join(".app");
    let out = link(&f, &[&folder], &[]);
    assert!(out.status.success(), "{}", output(&out));
    assert!(folder.is_symlink());
    assert_eq!(
        fs::read_to_string(live.join(".app/prefs.json")).unwrap(),
        "b\n"
    );
    assert_eq!(backed_up(&f, ".app/prefs.json"), "a\n");
    assert!(
        stdout(&out).contains("Kept your ~/.app/prefs.json; the repository's older copy is in "),
        "{}",
        output(&out)
    );
    let manifest = fs::read_to_string(live.join("dotfiles.toml")).unwrap();
    assert!(manifest.contains("target = \".app\""), "{manifest}");
    assert!(!manifest.contains("prefs.json"), "{manifest}");
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    let check = f.run(&["check", "--repo", live.to_str().unwrap()]);
    assert!(check.status.success(), "{}", output(&check));
}

#[test]
fn a_linked_folder_survives_an_app_saving_by_replacing_the_file() {
    let f = Fixture::new();
    let (live, prefs) = replaced_by_an_app(&f, "a\n", "b\n");
    let folder = f.home().join(".app");
    assert!(link(&f, &[&folder], &[]).status.success());
    let tmp = folder.join("prefs.json.tmp");
    write(&tmp, "c\n");
    fs::rename(&tmp, &prefs).unwrap();
    assert!(folder.is_symlink());
    assert_eq!(
        fs::read_to_string(live.join(".app/prefs.json")).unwrap(),
        "c\n"
    );
}

#[test]
fn a_folder_takes_in_files_still_linked() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    let a = home.join(".app/a.conf");
    let b = home.join(".app/sub/b.conf");
    write(&a, "a\n");
    write(&b, "b\n");
    write(&home.join(".app/c.conf"), "c\n");
    assert!(link(&f, &[&a, &b], &[]).status.success());

    let out = link(&f, &[&home.join(".app")], &[]);
    assert!(out.status.success(), "{}", output(&out));
    for (file, text) in [("a.conf", "a\n"), ("sub/b.conf", "b\n"), ("c.conf", "c\n")] {
        assert_eq!(
            fs::read_to_string(live.join(".app").join(file)).unwrap(),
            text
        );
    }
    assert!(
        !home.join(".dotfiles-backup").exists(),
        "nothing to back up"
    );
    let manifest = fs::read_to_string(live.join("dotfiles.toml")).unwrap();
    let entries = manifest.lines().filter(|l| *l == "[[link]]").count();
    assert_eq!(entries, 1, "{manifest}");
}

#[test]
fn a_folder_whose_repository_copy_holds_more_is_refused_and_nothing_moves() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    let a = home.join(".app/a.conf");
    write(&a, "a\n");
    assert!(link(&f, &[&a], &[]).status.success());
    write(&live.join(".app/extra"), "only in the repository\n");
    git(&live, &["add", "."]);
    git(&live, &["commit", "-qm", "extra"]);

    let out = link(&f, &[&home.join(".app")], &[]);
    assert_eq!(out.status.code(), Some(2), "{}", output(&out));
    assert!(
        stderr(&out).contains("the repository already has .app"),
        "{}",
        output(&out)
    );
    assert!(a.is_symlink() && !home.join(".app").is_symlink());
}

#[test]
fn status_points_a_replaced_link_to_its_folder() {
    let f = Fixture::new();
    let (live, _) = replaced_by_an_app(&f, "old\n", "new\n");
    let status = on_live(&f, &live, &["status"]);
    assert_eq!(status.status.code(), Some(1), "{}", output(&status));
    let text = stdout(&status);
    assert!(
        text.contains("1 of 1 not linked (e.g. .app/prefs.json); see below"),
        "{text}"
    );
    assert!(
        text.contains(
            "~/.app/prefs.json is no longer a link: an app replaced it with a regular file that \
             differs from the repository's. Link its folder instead"
        ),
        "{text}"
    );
    assert!(text.contains("dotfiles link ~/.app"), "{text}");
}

#[test]
fn repair_says_where_it_set_aside_a_file_that_differs() {
    let f = Fixture::new();
    let (live, prefs) = replaced_by_an_app(&f, "old\n", "new\n");
    let dry = on_live(&f, &live, &["repair", "--dry-run"]);
    assert!(
        stdout(&dry).contains("Warning: ~/.app/prefs.json differs from the repository's copy"),
        "{}",
        output(&dry)
    );
    assert_eq!(fs::read_to_string(&prefs).unwrap(), "new\n");

    let fixed = on_live(&f, &live, &["repair"]);
    assert!(
        stdout(&fixed).contains(
            "Warning: ~/.app/prefs.json differed from the repository's copy; yours is in "
        ),
        "{}",
        output(&fixed)
    );
    assert!(prefs.is_symlink());
    assert_eq!(backed_up(&f, ".app/prefs.json"), "new\n");
}
