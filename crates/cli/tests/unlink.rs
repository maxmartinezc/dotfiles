//! `unlink`, the reverse of `link`, and how both put everything back when
//! they fail part way.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;

use common::{Fixture, git, link, log, output, start, stderr, stdout, unlink, write};

#[test]
fn unlink_puts_files_back_and_forgets_them() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".config/nvim/init.lua"), "-- nvim\n");
    let paths = [home.join(".zshrc"), home.join(".config/nvim")];
    assert!(link(&f, &[&paths[0], &paths[1]], &[]).status.success());

    let dry = unlink(&f, &[&paths[1]], &["--dry-run"]);
    assert!(dry.status.success(), "{}", output(&dry));
    assert!(
        stdout(&dry).contains("Would unlink ~/.config/nvim (back from .config/nvim)"),
        "{}",
        output(&dry)
    );
    assert!(paths[1].is_symlink());

    let out = unlink(&f, &[&paths[0], &paths[1]], &[]);
    assert!(out.status.success(), "{}", output(&out));
    assert!(!paths[0].is_symlink());
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "export A=1\n");
    assert_eq!(
        fs::read_to_string(paths[1].join("init.lua")).unwrap(),
        "-- nvim\n"
    );
    assert!(!live.join(".zshrc").exists() && !live.join(".config").exists());
    let manifest = fs::read_to_string(live.join("dotfiles.toml")).unwrap();
    assert!(!manifest.lines().any(|l| l == "[[link]]"), "{manifest}");
    assert!(manifest.starts_with("# dotfiles.toml:"), "{manifest}");
    assert!(
        log(&live).starts_with("Unlink .zshrc, .config/nvim\n"),
        "{}",
        log(&live)
    );
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    assert!(
        stdout(&out).contains("Run dotfiles sync to save this to my-dotfiles."),
        "{}",
        output(&out)
    );
    let check = f.run(&["check", "--repo", live.to_str().unwrap()]);
    assert!(check.status.success(), "{}", output(&check));
}

#[test]
fn unlink_refuses_what_it_does_not_manage() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".bashrc"), "x\n");
    assert!(link(&f, &[&home.join(".zshrc")], &[]).status.success());
    // A file the manifest does not list, and a path outside home.
    for path in [home.join(".bashrc"), f.dir.path().join("outside")] {
        let out = unlink(&f, &[&path], &[]);
        assert_eq!(out.status.code(), Some(2), "{path:?}: {}", output(&out));
    }
    fs::remove_file(home.join(".zshrc")).unwrap();
    write(&home.join(".zshrc"), "replaced\n");
    let out = unlink(&f, &[&home.join(".zshrc")], &[]);
    assert_eq!(out.status.code(), Some(2), "{}", output(&out));
    assert!(stderr(&out).contains("is not the link"), "{}", output(&out));
    assert_eq!(
        fs::read_to_string(home.join(".zshrc")).unwrap(),
        "replaced\n"
    );
    assert!(live.join(".zshrc").is_file());
    assert_eq!(log(&live).lines().count(), 3, "{}", log(&live));
}

#[test]
fn link_and_unlink_put_everything_back_when_the_commit_fails() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".gitconfig"), "[user]\n");
    assert!(link(&f, &[&home.join(".gitconfig")], &[]).status.success());
    let manifest = fs::read_to_string(live.join("dotfiles.toml")).unwrap();
    let hook = live.join(".git/hooks/pre-commit");
    write(&hook, "#!/bin/sh\nexit 1\n");
    std::process::Command::new("chmod")
        .args(["+x", hook.to_str().unwrap()])
        .status()
        .unwrap();

    let out = link(&f, &[&home.join(".zshrc")], &[]);
    assert_eq!(out.status.code(), Some(1), "{}", output(&out));
    assert!(
        stderr(&out).contains("everything was put back"),
        "{}",
        output(&out)
    );
    assert!(!home.join(".zshrc").is_symlink());
    assert_eq!(
        fs::read_to_string(home.join(".zshrc")).unwrap(),
        "export A=1\n"
    );

    let out = unlink(&f, &[&home.join(".gitconfig")], &[]);
    assert_eq!(out.status.code(), Some(1), "{}", output(&out));
    assert_eq!(
        fs::read_link(home.join(".gitconfig")).unwrap(),
        live.join(".gitconfig")
    );

    assert_eq!(
        fs::read_to_string(live.join("dotfiles.toml")).unwrap(),
        manifest
    );
    assert!(!live.join(".zshrc").exists());
    let status = git(&live, &["status", "--porcelain"]);
    assert!(status.is_empty(), "{status}");
    assert_eq!(log(&live).lines().count(), 3, "{}", log(&live));
}
