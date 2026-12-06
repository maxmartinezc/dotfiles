//! Shared helpers: a scratch home and a dotfiles repository fixture.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::missing_panics_doc,
    clippy::new_without_default,
    clippy::must_use_candidate,
    missing_docs
)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A Git identity for the commits dotfiles makes in tests.
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@example.com"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@example.com"),
];

pub const MANIFEST: &str = r#"
[[link]]
source = "shell/zshrc"
target = ".zshrc"

[[link]]
source = "config/app"
target = ".config/app"

[[tool]]
command = "sh"
required = true

[check]
require_readmes = true
covered = ["shell", "config"]
"#;

pub struct Fixture {
    pub dir: tempfile::TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let f = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(f.home()).unwrap();
        let repo = f.repo();
        write(&repo.join("dotfiles.toml"), MANIFEST);
        write(&repo.join("README.md"), "fixture\n");
        write(&repo.join("shell/README.md"), "shell\n");
        write(&repo.join("shell/zshrc"), "export A=1\n");
        write(&repo.join("config/README.md"), "config\n");
        write(&repo.join("config/app/README.md"), "app\n");
        write(&repo.join("config/app/settings"), "x=1\n");
        git(&repo, &["init", "-q", "-b", "master"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "initial"]);
        f
    }

    pub fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }
    pub fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
    pub fn repo(&self) -> PathBuf {
        self.dir.path().join("repo")
    }

    /// Runs dotfiles with HOME pointing at the scratch home.
    pub fn run(&self, args: &[&str]) -> Output {
        self.run_with_input(args, "")
    }

    /// Runs dotfiles with `input` on standard input (answers to its questions).
    pub fn run_with_input(&self, args: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dotfiles"))
            .args(args)
            .env("HOME", self.home())
            .env_remove("DOTFILES_REPO")
            .envs(IDENTITY)
            .current_dir(self.dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    /// A bare repository standing in for a new GitHub repository: one commit
    /// with a LICENSE, and no dotfiles.toml.
    pub fn empty_origin(&self) -> PathBuf {
        let origin = self.dir.path().join("my-dotfiles.git");
        let seed = self.dir.path().join("seed");
        write(&seed.join("LICENSE"), "license\n");
        git(&seed, &["init", "-q", "-b", "master"]);
        git(&seed, &["add", "-A"]);
        git(&seed, &["commit", "-qm", "Initial commit"]);
        git(
            self.dir.path(),
            &[
                "clone",
                "-q",
                "--bare",
                seed.to_str().unwrap(),
                origin.to_str().unwrap(),
            ],
        );
        origin
    }

    /// Runs dotfiles on the fixture repository with the scratch home as `--home`.
    pub fn run_home(&self, args: &[&str]) -> Output {
        self.run_on(&self.repo(), args)
    }

    /// Runs dotfiles on `repo` with the scratch home as `--home`.
    pub fn run_on(&self, repo: &Path, args: &[&str]) -> Output {
        let home = self.home();
        let mut all: Vec<&str> = args.to_vec();
        all.extend([
            "--home",
            home.to_str().unwrap(),
            "--repo",
            repo.to_str().unwrap(),
        ]);
        self.run(&all)
    }

    /// A bare `origin` with the fixture pushed, and a live clone of it.
    pub fn origin_and_live(&self) -> (PathBuf, PathBuf) {
        let origin = self.dir.path().join("origin.git");
        let live = self.dir.path().join("live");
        let (o, l) = (origin.to_str().unwrap(), live.to_str().unwrap());
        git(
            self.dir.path(),
            &["clone", "-q", "--bare", self.repo().to_str().unwrap(), o],
        );
        git(self.dir.path(), &["clone", "-q", o, l]);
        (origin, live)
    }

    /// Commits a change to `file` in the fixture repository and pushes it.
    pub fn push_change(&self, origin: &Path, file: &str, text: &str) {
        write(&self.repo().join(file), text);
        git(&self.repo(), &["commit", "-qam", "upstream change"]);
        git(
            &self.repo(),
            &["push", "-q", origin.to_str().unwrap(), "master"],
        );
    }
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

pub fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Standard output then standard error, for assertion messages.
pub fn output(o: &Output) -> String {
    format!("{}{}", stdout(o), stderr(o))
}

// The from-scratch flow: init, link, unlink.

/// `init` from an empty origin on the scratch home; returns the live checkout.
pub fn start(f: &Fixture) -> (PathBuf, PathBuf) {
    let origin = f.empty_origin();
    let home = f.home();
    let out = f.run(&[
        "init",
        origin.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", output(&out));
    (origin, home.canonicalize().unwrap().join(".dotfiles"))
}

pub fn link(f: &Fixture, paths: &[&Path], extra: &[&str]) -> Output {
    run_paths(f, "link", paths, extra)
}

pub fn unlink(f: &Fixture, paths: &[&Path], extra: &[&str]) -> Output {
    run_paths(f, "unlink", paths, extra)
}

fn run_paths(f: &Fixture, command: &str, paths: &[&Path], extra: &[&str]) -> Output {
    let home = f.home();
    let mut args = vec![command];
    args.extend(paths.iter().map(|p| p.to_str().unwrap()));
    args.extend(extra);
    args.extend(["--home", home.to_str().unwrap()]);
    f.run(&args)
}

pub fn log(repo: &Path) -> String {
    git(repo, &["log", "--format=%s"])
}
