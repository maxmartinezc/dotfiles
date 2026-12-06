//! The manifest as written, before validation.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawManifest {
    #[serde(default)]
    pub link: Vec<RawLink>,
    #[serde(default)]
    pub tool: Vec<RawTool>,
    #[serde(default)]
    pub step: Vec<RawStep>,
    #[serde(default)]
    pub check: RawCheck,
    #[serde(default)]
    pub todo: Vec<RawTodo>,
    #[serde(default)]
    pub watcher: RawWatcher,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawLink {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawTool {
    pub command: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub hint: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawStep {
    pub name: String,
    pub kind: String,
    pub file: Option<String>,
    pub run: Option<String>,
    pub package: Option<String>,
    pub version_file: Option<String>,
    pub command: Option<String>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    pub watch: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCheck {
    #[serde(default)]
    pub require_readmes: bool,
    #[serde(default)]
    pub covered: Vec<String>,
    #[serde(default)]
    pub brewfiles: Vec<String>,
    #[serde(default)]
    pub allow: Vec<RawAllow>,
    #[serde(default)]
    pub limit: Vec<RawLimit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawAllow {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawLimit {
    pub files: Vec<String>,
    pub pattern: String,
    pub max: usize,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawTodo {
    pub text: String,
    pub if_command: Option<String>,
    pub unless_exists: Option<String>,
    pub if_linked_now: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawWatcher {
    pub default: Option<String>,
}
