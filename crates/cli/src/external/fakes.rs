//! In-memory stand-ins for the outside programs, for tests.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{External, Homebrew, Launchd, Notifier, Npm, Prompt, Scripts, Tools};

/// Every fake, with handy defaults: every tool found, Homebrew satisfied.
#[derive(Default)]
pub struct Fakes {
    pub tools: FakeTools,
    pub homebrew: FakeHomebrew,
    pub npm: FakeNpm,
    pub scripts: FakeScripts,
    pub launchd: FakeLaunchd,
    pub notifier: FakeNotifier,
    pub prompt: FakePrompt,
}

impl Fakes {
    /// The fakes as the commands see them.
    pub fn external(&self) -> External<'_> {
        External {
            tools: &self.tools,
            homebrew: &self.homebrew,
            npm: &self.npm,
            scripts: &self.scripts,
            launchd: &self.launchd,
            notifier: &self.notifier,
            prompt: &self.prompt,
        }
    }
}

/// PATH lookups: everything is found except `missing`.
#[derive(Default)]
pub struct FakeTools {
    pub missing: RefCell<BTreeSet<String>>,
}

impl Tools for FakeTools {
    fn found(&self, command: &str) -> bool {
        !self.missing.borrow().contains(command)
    }
}

/// Homebrew: satisfied unless `unsatisfied`; installing works unless `fails`.
#[derive(Default)]
pub struct FakeHomebrew {
    pub unsatisfied: RefCell<bool>,
    pub fails: RefCell<bool>,
    pub installs: RefCell<Vec<PathBuf>>,
    /// How many times `satisfied` was asked.
    pub checks: RefCell<usize>,
}

impl Homebrew for FakeHomebrew {
    fn satisfied(&self, _brewfile: &Path) -> bool {
        *self.checks.borrow_mut() += 1;
        !*self.unsatisfied.borrow()
    }
    fn install(&self, brewfile: &Path) -> bool {
        self.installs.borrow_mut().push(brewfile.to_path_buf());
        let ok = !*self.fails.borrow();
        if ok {
            *self.unsatisfied.borrow_mut() = false;
        }
        ok
    }
}

/// npm: installs always work.
#[derive(Default)]
pub struct FakeNpm {
    pub installed: RefCell<BTreeMap<String, String>>,
}

impl Npm for FakeNpm {
    fn installed(&self, package: &str) -> Option<String> {
        self.installed.borrow().get(package).cloned()
    }
    fn install(&self, package: &str, version: &str) -> bool {
        self.installed
            .borrow_mut()
            .insert(package.into(), version.into());
        true
    }
}

/// A script run: the script and its extra environment.
pub type Run = (PathBuf, Vec<(String, String)>);

/// Scripts: records each run and its environment; fails the scripts in `fail`.
#[derive(Default)]
pub struct FakeScripts {
    pub runs: RefCell<Vec<Run>>,
    pub fail: RefCell<BTreeSet<PathBuf>>,
}

impl Scripts for FakeScripts {
    fn run(&self, script: &Path, env: &[(&str, &str)]) -> bool {
        let env = env
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        self.runs.borrow_mut().push((script.to_path_buf(), env));
        !self.fail.borrow().contains(script)
    }
}

/// launchd: tracks loaded labels.
#[derive(Default)]
pub struct FakeLaunchd {
    pub loaded: RefCell<BTreeSet<String>>,
}

impl Launchd for FakeLaunchd {
    fn loaded(&self, label: &str) -> Option<bool> {
        Some(self.loaded.borrow().contains(label))
    }
    fn load(&self, label: &str, _plist: &Path) -> Result<bool, String> {
        self.loaded.borrow_mut().insert(label.into());
        Ok(true)
    }
    fn unload(&self, label: &str) {
        self.loaded.borrow_mut().remove(label);
    }
}

/// Notifications: records each message.
#[derive(Default)]
pub struct FakeNotifier {
    pub sent: RefCell<Vec<String>>,
}

impl Notifier for FakeNotifier {
    fn notify(&self, _title: &str, _subtitle: &str, message: &str) -> Result<(), String> {
        self.sent.borrow_mut().push(message.into());
        Ok(())
    }
}

/// Questions: records each one and answers `yes`.
#[derive(Default)]
pub struct FakePrompt {
    pub yes: RefCell<bool>,
    pub asked: RefCell<Vec<String>>,
}

impl Prompt for FakePrompt {
    fn confirm(&self, question: &str) -> bool {
        self.asked.borrow_mut().push(question.into());
        *self.yes.borrow()
    }

    fn ask(&self, question: &str) -> String {
        self.asked.borrow_mut().push(question.into());
        String::new()
    }
}
