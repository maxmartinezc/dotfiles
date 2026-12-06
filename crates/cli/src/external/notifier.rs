//! macOS notifications, through `osascript`.

use std::process::Command;

use super::Notifier;

/// Shows notifications with `osascript`.
#[derive(Debug, Default)]
pub struct Osascript;

impl Notifier for Osascript {
    fn notify(&self, title: &str, subtitle: &str, message: &str) -> Result<(), String> {
        let script = "display notification (item 1 of argv) with title (item 2 of argv) subtitle (item 3 of argv)";
        let status = Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                script,
                "-e",
                "end run",
                message,
                title,
                subtitle,
            ])
            .status()
            .map_err(|e| format!("cannot run osascript: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("osascript failed".into())
        }
    }
}
