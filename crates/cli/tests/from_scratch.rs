//! Starting from nothing, as anybody would: an empty repository, `init`,
//! `link` the files to keep, and `sync` to push them after confirming.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;

use common::{Fixture, git, link, log, output, start, stderr, stdout, write};

#[test]
fn init_on_an_empty_repository_starts_a_manifest() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    assert!(live.join("dotfiles.toml").is_file());
    assert!(
        log(&live).starts_with("Start dotfiles.toml\n"),
        "{}",
        log(&live)
    );
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    // The live checkout stays on the default branch.
    assert_eq!(
        git(&live, &["symbolic-ref", "--short", "HEAD"]).trim(),
        "master"
    );
}

#[test]
fn link_moves_files_into_the_repository_links_them_back_and_commits() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".config/nvim/init.lua"), "-- nvim\n");
    let out = link(&f, &[&home.join(".zshrc"), &home.join(".config/nvim")], &[]);
    assert!(out.status.success(), "{}", output(&out));
    assert_eq!(
        fs::read_link(home.join(".zshrc")).unwrap(),
        live.join(".zshrc")
    );
    assert_eq!(
        fs::read_link(home.join(".config/nvim")).unwrap(),
        live.join(".config/nvim")
    );
    assert_eq!(
        fs::read_to_string(live.join(".config/nvim/init.lua")).unwrap(),
        "-- nvim\n"
    );
    let manifest = fs::read_to_string(live.join("dotfiles.toml")).unwrap();
    assert!(manifest.contains("source = \".zshrc\""), "{manifest}");
    assert!(manifest.contains("target = \".config/nvim\""), "{manifest}");
    assert!(
        log(&live).starts_with("Link .zshrc, .config/nvim\n"),
        "{}",
        log(&live)
    );
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    assert!(
        stdout(&out).contains("2 commits to push; run: dotfiles sync"),
        "{}",
        output(&out)
    );

    // A later install finds everything linked, and check passes.
    let again = f.run(&["install", "--home", home.to_str().unwrap()]);
    assert!(
        stdout(&again).contains("Already linked"),
        "{}",
        output(&again)
    );
    let check = f.run(&["check", "--repo", live.to_str().unwrap()]);
    assert!(check.status.success(), "{}", output(&check));
}

#[test]
fn link_refuses_secrets_links_and_paths_outside_home() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".ssh/config"), "Host x\n");
    write(&home.join(".npmrc"), "//registry/:_authToken=x\n");
    write(
        &home.join(".tokenrc"),
        "token = ghp_abcdefghijklmnopqrstuvwxyz0123456789\n",
    );
    let outside = f.dir.path().join("outside");
    write(&outside, "x\n");
    for path in [
        home.join(".ssh/config"),
        home.join(".npmrc"),
        home.join(".tokenrc"),
        outside,
    ] {
        let out = link(&f, &[&path], &[]);
        assert_eq!(out.status.code(), Some(2), "{path:?}: {}", output(&out));
        assert!(path.is_file() && !path.is_symlink(), "{path:?} was touched");
    }
    assert!(stderr(&link(&f, &[&home.join(".ssh/config")], &[])).contains("never track"));
    assert_eq!(log(&live).lines().count(), 2, "{}", log(&live));

    write(&home.join(".zshrc"), "export A=1\n");
    assert!(link(&f, &[&home.join(".zshrc")], &[]).status.success());
    let twice = link(&f, &[&home.join(".zshrc")], &[]);
    assert_eq!(twice.status.code(), Some(2), "{}", output(&twice));
    assert!(stderr(&twice).contains("already"), "{}", output(&twice));
}

#[test]
fn link_dry_run_and_as_choose_without_or_with_changes() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    let dry = link(&f, &[&home.join(".zshrc")], &["--dry-run"]);
    assert!(dry.status.success(), "{}", output(&dry));
    assert!(
        stdout(&dry).contains("Would link ~/.zshrc as .zshrc"),
        "{}",
        output(&dry)
    );
    assert!(!home.join(".zshrc").is_symlink());

    let out = link(&f, &[&home.join(".zshrc")], &["--as", "shell/zshrc"]);
    assert!(out.status.success(), "{}", output(&out));
    assert_eq!(
        fs::read_link(home.join(".zshrc")).unwrap(),
        live.join("shell/zshrc")
    );
}

#[test]
fn sync_pushes_only_after_confirmation() {
    let f = Fixture::new();
    let (origin, live) = start(&f);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    assert!(link(&f, &[&home.join(".zshrc")], &[]).status.success());
    let sync = |input: &str| f.run_with_input(&["sync", "--home", home.to_str().unwrap()], input);

    let declined = sync("n\n");
    assert!(declined.status.success(), "{}", output(&declined));
    assert!(
        stdout(&declined).contains("Link .zshrc"),
        "{}",
        output(&declined)
    );
    assert!(
        stdout(&declined).contains("Push 2 commits to origin/master? [y/N]"),
        "{}",
        output(&declined)
    );
    assert!(
        stdout(&declined).contains("Nothing was pushed."),
        "{}",
        output(&declined)
    );
    assert_eq!(log(&origin), "Initial commit\n");

    let pushed = sync("y\n");
    assert!(pushed.status.success(), "{}", output(&pushed));
    assert!(
        stdout(&pushed).contains("Pushed 2 commits to origin/master."),
        "{}",
        output(&pushed)
    );
    assert!(
        log(&origin).starts_with("Link .zshrc\n"),
        "{}",
        log(&origin)
    );
    assert!(stdout(&sync("")).contains("Nothing to push."));

    let status = f.run(&[
        "status",
        "--home",
        home.to_str().unwrap(),
        "--repo",
        live.to_str().unwrap(),
    ]);
    assert!(
        stdout(&status).contains("on master, clean"),
        "{}",
        output(&status)
    );
}

#[test]
fn sync_asks_for_an_update_first_when_origin_moved_on() {
    let f = Fixture::new();
    let (origin, _) = start(&f);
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
    write(&other.join("notes"), "x\n");
    git(&other, &["add", "notes"]);
    git(&other, &["commit", "-qm", "from another Mac"]);
    git(&other, &["push", "-q", "origin", "master"]);
    let home = f.home();
    write(&home.join(".zshrc"), "export A=1\n");
    assert!(link(&f, &[&home.join(".zshrc")], &[]).status.success());
    let out = f.run_with_input(&["sync", "--home", home.to_str().unwrap()], "y\n");
    assert_eq!(out.status.code(), Some(1), "{}", output(&out));
    assert!(
        stderr(&out).contains("run: dotfiles update"),
        "{}",
        output(&out)
    );
}

#[test]
fn link_accepts_home_paths_and_previews_what_a_folder_commits() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();

    // A file an app wrote with an absolute home path links; check notes it and passes.
    write(
        &home.join(".codex/hooks.json"),
        "{\"run\": \"/Users/someone/hook.sh\"}\n",
    );
    let out = link(&f, &[&home.join(".codex/hooks.json")], &[]);
    assert!(out.status.success(), "{}", output(&out));
    let check = f.run(&["check", "--repo", live.to_str().unwrap()]);
    assert!(check.status.success(), "{}", output(&check));
    assert!(
        stdout(&check).contains("note: .codex/hooks.json:1: mentions a /Users home path"),
        "{}",
        output(&check)
    );

    // The dry run lists what a folder will commit, without what .gitignore leaves out;
    // an ignored file is not screened, since it is never committed.
    write(&live.join(".gitignore"), "*.lock\n");
    git(&live, &["add", ".gitignore"]);
    git(&live, &["commit", "-qm", "Ignore lock files"]);
    write(&home.join(".config/app/a.conf"), "a\n");
    write(&home.join(".config/app/sub/c.conf"), "c\n");
    write(
        &home.join(".config/app/cache.lock"),
        "token = ghp_abcdefghijklmnopqrstuvwxyz0123456789\n",
    );
    let dry = link(&f, &[&home.join(".config/app")], &["--dry-run"]);
    assert!(dry.status.success(), "{}", output(&dry));
    let text = stdout(&dry);
    assert!(
        text.contains(
            "Would link ~/.config/app as .config/app (2 files; 1 ignored by .gitignore):"
        ),
        "{text}"
    );
    assert!(text.contains("\n  a.conf\n  sub/c.conf"), "{text}");
    assert!(!text.contains("cache.lock"), "{text}");

    let out = link(&f, &[&home.join(".config/app")], &[]);
    assert!(out.status.success(), "{}", output(&out));
    let tracked = git(&live, &["ls-files", ".config/app"]);
    assert_eq!(tracked, ".config/app/a.conf\n.config/app/sub/c.conf\n");
}
