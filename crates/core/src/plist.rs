//! The watcher's launchd agent definition.

/// The launchd label of the watcher agent.
pub const WATCH_LABEL: &str = "local.dotfiles.watcher";
/// Labels used by earlier versions; their agents are removed on install.
pub const LEGACY_LABELS: [&str; 1] = ["com.dotfiles.repo-watch"];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Renders the agent plist that runs `<program> watch run --repo <repo>`.
#[must_use]
pub fn render(program: &str, repo: &str, seconds: u32) -> String {
    let args = [program, "watch", "run", "--repo", repo]
        .map(|a| format!("    <string>{}</string>\n", escape(a)))
        .concat();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{WATCH_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
{args}  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key>
    <string>/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>StartInterval</key>
  <integer>{seconds}</integer>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_arguments() {
        let p = render("/bin/dotfiles", "/a&b", 3600);
        assert!(p.contains("<string>/a&amp;b</string>"));
        assert!(p.contains("<integer>3600</integer>"));
        assert!(p.contains(WATCH_LABEL));
    }
}
