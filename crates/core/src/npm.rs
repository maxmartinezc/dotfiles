//! Pinned global npm packages: the pin file and `npm list` output.

/// Reads a pinned version (digits and dots only).
///
/// # Errors
/// Returns a message when the pin is empty or not a plain version.
pub fn parse_pin(text: &str) -> Result<String, String> {
    let v: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if v.is_empty() || !v.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("invalid pinned version '{v}'"));
    }
    Ok(v)
}

/// Finds the installed version of `package` in `npm list --global --depth=0` output.
#[must_use]
pub fn installed_version(npm_list: &str, package: &str) -> Option<String> {
    let needle = format!("{package}@");
    npm_list.lines().find_map(|line| {
        let start = line.find(&needle)? + needle.len();
        let version: String = line[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        (!version.is_empty()).then_some(version)
    })
}

/// True when the `installed` version is the `wanted` pin and the package's
/// command, if it has one, is on PATH (`command_found`).
#[must_use]
pub fn is_current(installed: Option<&str>, wanted: &str, command_found: bool) -> bool {
    installed == Some(wanted) && command_found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_pins_and_versions() {
        assert_eq!(parse_pin(" 0.0.49\n"), Ok("0.0.49".into()));
        assert!(parse_pin("latest").is_err());
        let out = "/opt/homebrew/lib\n└── @anthropic-ai/sandbox-runtime@0.0.49\n";
        assert_eq!(
            installed_version(out, "@anthropic-ai/sandbox-runtime"),
            Some("0.0.49".into())
        );
        assert_eq!(installed_version("/x\n└── (empty)\n", "@a/b"), None);
    }
}
