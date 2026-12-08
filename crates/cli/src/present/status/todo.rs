//! The "To do by hand" lines of the status view.

use dotfiles_core::status::{ManualTodo, Replaced};

use super::count;
use crate::outcome::PROGRAM;

/// One thing to do by hand, in words.
pub(super) fn todo(t: &ManualTodo) -> String {
    match t {
        ManualTodo::Save { changes, .. } => format!(
            "save the {} with {PROGRAM} sync, or throw them away with {PROGRAM} discard",
            count(*changes)
        ),
        ManualTodo::Manifest(text) => text.clone(),
        ManualTodo::AllowWatcher => {
            format!(
                "if you get no alerts, allow {PROGRAM} under System Settings, Login Items & Extensions"
            )
        }
        ManualTodo::FreshSessions => "open fresh shell and agent sessions".into(),
        ManualTodo::Replaced {
            target,
            source,
            how,
            folder,
        } => replaced(target, source, *how, folder.as_deref()),
    }
}

/// What to do about a link an app replaced with a regular file.
fn replaced(target: &str, source: &str, how: Replaced, folder: Option<&str>) -> String {
    let what = match how {
        Replaced::Same => "a regular file (the same as the repository's)",
        Replaced::Differs => "a regular file that differs from the repository's",
    };
    let head = format!("~/{target} is no longer a link: an app replaced it with {what}");
    match (folder, how) {
        (Some(dir), _) => format!(
            "{head}. Link its folder instead, which keeps yours and survives the app's saves \
             (if the folder is only that app's): {PROGRAM} link ~/{dir}"
        ),
        (None, Replaced::Same) => format!("{head}. Link it again: {PROGRAM} repair"),
        (None, Replaced::Differs) => format!(
            "{head}. To keep yours, copy it over the repository's {source}, then: {PROGRAM} repair"
        ),
    }
}
