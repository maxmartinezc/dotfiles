//! The commands on a "real" home made of temporary folders: real files and
//! Git, fake Homebrew, npm, scripts, launchd, and notifications.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use dotfiles_core::place::Place;
use dotfiles_core::plist::WATCH_LABEL;

use super::{Ctx, RepairOptions, repair, watch};
use crate::args::WatchArg;
use crate::error::Error;
use crate::external::fakes::Fakes;
use crate::outcome::Outcome;

const MANIFEST: &str = r#"
[[link]]
source = "shell/zshrc"
target = ".zshrc"

[[tool]]
command = "herdr"
required = true

[[step]]
name = "Packages"
kind = "brew-bundle"
file = "Brewfile"

[[step]]
name = "Editor"
kind = "script"
run = "editor.sh"
needs = ["Packages"]
watch = ["editor.sh"]

[[step]]
name = "SRT"
kind = "npm-global"
package = "srt-pkg"
version_file = "srt.txt"
command = "srt"
"#;

fn git(dir: &Path, args: &[&str]) {
    let ok = Process::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(ok, "git {args:?}");
}

/// A live checkout and a home in a temporary folder.
struct Mac {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
    fakes: Fakes,
}

impl Mac {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (home, repo) = (root.join("home"), root.join("home/.dotfiles"));
        for (path, text) in [
            ("dotfiles.toml", MANIFEST),
            ("shell/zshrc", "export A=1\n"),
            ("Brewfile", "brew \"jq\"\n"),
            ("editor.sh", "true\n"),
            ("srt.txt", "1.2.3\n"),
        ] {
            fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
            fs::write(repo.join(path), text).unwrap();
        }
        git(&repo, &["init", "-q", "-b", "master"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "initial"]);
        let fakes = Fakes::default();
        *fakes.homebrew.unsatisfied.borrow_mut() = true;
        Self {
            _dir: dir,
            repo,
            home,
            fakes,
        }
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            place: Place {
                repo: self.repo.clone(),
                home: self.home.clone(),
                real_home: true,
                live_checkout: true,
            },
            ext: self.fakes.external(),
            program: "/bin/dotfiles".into(),
            stamp: "s1".into(),
            repo_git: std::cell::OnceCell::new(),
        }
    }

    fn repair(&self, opts: &RepairOptions) -> (Outcome, Result<(), Error>) {
        let mut out = Outcome::default();
        let result = repair::repair(&self.ctx(), opts, &mut out);
        (out, result)
    }
}

fn text(out: &Outcome) -> String {
    format!("{}\n{}", out.stdout.join("\n"), out.stderr.join("\n"))
}

#[test]
fn install_sets_up_the_mac() {
    let mac = Mac::new();
    let (out, result) = mac.repair(&RepairOptions::default());
    assert_eq!(result, Ok(()), "{}", text(&out));
    assert_eq!(out.code, 0, "{}", text(&out));
    let t = text(&out);
    assert!(
        t.contains("Installing missing Homebrew packages from Brewfile (no upgrades)..."),
        "{t}"
    );
    assert!(
        t.contains("Installing srt-pkg@1.2.3 (current: absent)"),
        "{t}"
    );
    assert!(t.contains("Done: this Mac matches the repository."), "{t}");
    assert_eq!(mac.fakes.homebrew.installs.borrow().len(), 1);
    let runs = mac.fakes.scripts.runs.borrow();
    assert_eq!(runs.len(), 1);
    assert!(
        runs[0]
            .1
            .contains(&("DOTFILES_BREW_DONE".into(), "1".into()))
    );
    assert!(mac.fakes.launchd.loaded.borrow().contains(WATCH_LABEL));
    assert_eq!(mac.ctx().git().branch().as_deref(), Some("master"));
    assert_eq!(
        fs::read_link(mac.home.join(".zshrc")).unwrap(),
        mac.repo.join("shell/zshrc")
    );
}

#[test]
fn a_failed_step_blocks_the_steps_that_need_it() {
    let mac = Mac::new();
    *mac.fakes.homebrew.fails.borrow_mut() = true;
    let (out, result) = mac.repair(&RepairOptions::default());
    assert_eq!(result, Ok(()));
    assert_eq!(out.code, 1);
    let t = text(&out);
    assert!(t.contains("Step failed: Packages"), "{t}");
    assert!(t.contains("Skipping Editor because Packages failed"), "{t}");
    assert!(t.contains("Failed steps: Packages"), "{t}");
    assert!(mac.fakes.scripts.runs.borrow().is_empty());
    assert_eq!(
        mac.fakes
            .npm
            .installed
            .borrow()
            .get("srt-pkg")
            .map(String::as_str),
        Some("1.2.3")
    );
}

#[test]
fn after_an_update_runs_only_changed_steps() {
    let mac = Mac::new();
    let head = mac.ctx().git().head();
    fs::write(mac.repo.join("editor.sh"), "true # changed\n").unwrap();
    git(&mac.repo, &["commit", "-qam", "change the editor setup"]);
    let (out, _) = mac.repair(&RepairOptions {
        since: head,
        ..RepairOptions::default()
    });
    let t = text(&out);
    assert!(
        t.contains("Unchanged by what came in, skipped: Packages, SRT"),
        "{t}"
    );
    assert_eq!(mac.fakes.scripts.runs.borrow().len(), 1);
    assert!(mac.fakes.homebrew.installs.borrow().is_empty());
}

#[test]
fn repair_asks_homebrew_once_when_nothing_is_missing() {
    let mac = Mac::new();
    *mac.fakes.homebrew.unsatisfied.borrow_mut() = false;
    let (out, _) = mac.repair(&RepairOptions::default());
    assert!(
        text(&out).contains("Done: this Mac matches"),
        "{}",
        text(&out)
    );
    assert_eq!(*mac.fakes.homebrew.checks.borrow(), 1);
}

#[test]
fn a_bad_pin_fails_its_step() {
    let mac = Mac::new();
    fs::write(mac.repo.join("srt.txt"), "latest\n").unwrap();
    let (out, _) = mac.repair(&RepairOptions::default());
    let t = text(&out);
    assert!(
        t.contains("srt.txt: invalid pinned version 'latest'"),
        "{t}"
    );
    assert!(t.contains("Failed steps: SRT"), "{t}");
}

#[test]
fn refuses_before_any_change_when_a_tool_is_missing() {
    let mac = Mac::new();
    mac.fakes.tools.missing.borrow_mut().insert("herdr".into());
    let (_, result) = mac.repair(&RepairOptions::default());
    assert_eq!(result, Err(Error::ToolsMissing(vec!["herdr".into()])));
    assert!(!mac.home.join(".zshrc").exists());

    mac.fakes.tools.missing.borrow_mut().clear();
    mac.fakes.tools.missing.borrow_mut().insert("brew".into());
    let (_, result) = mac.repair(&RepairOptions::default());
    assert_eq!(result, Err(Error::StepCommandMissing("brew".into())));
    assert!(!mac.home.join(".zshrc").exists());
}

#[test]
fn a_development_copy_refuses_real_changes() {
    let mac = Mac::new();
    let mut ctx = mac.ctx();
    ctx.place.live_checkout = false;
    let mut out = Outcome::default();
    let result = repair::repair(&ctx, &RepairOptions::default(), &mut out);
    assert!(
        matches!(result, Err(Error::NotLiveCheckout { what: "repair", .. })),
        "{result:?}"
    );
}

#[test]
fn the_watcher_turns_off_and_announces_each_state_once() {
    let mac = Mac::new();
    let _ = mac.repair(&RepairOptions::default());
    let ctx = mac.ctx();
    let mut out = Outcome::default();
    watch::watch(&ctx, WatchArg::Off, false, &mut out).unwrap();
    assert!(!mac.fakes.launchd.loaded.borrow().contains(WATCH_LABEL));
    assert!(!ctx.plists().path(WATCH_LABEL).exists());

    fs::write(mac.repo.join("shell/zshrc"), "export A=2\n").unwrap();
    for _ in 0..2 {
        watch::watch(&ctx, WatchArg::Run, false, &mut out).unwrap();
    }
    assert_eq!(
        *mac.fakes.notifier.sent.borrow(),
        vec!["1 change not saved to the repository yet".to_string()]
    );
}
