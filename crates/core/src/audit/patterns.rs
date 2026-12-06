//! Hand-written matchers for token-like strings and machine paths.

/// True for characters in `[A-Za-z0-9]`.
fn alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// True when, somewhere in `line`, `prefix` is followed by at least `min`
/// characters that satisfy `class`.
fn prefix_run(line: &str, prefix: &str, class: fn(char) -> bool, min: usize) -> bool {
    line.match_indices(prefix).any(|(i, _)| {
        line[i + prefix.len()..]
            .chars()
            .take_while(|c| class(*c))
            .count()
            >= min
    })
}

fn openai(line: &str) -> bool {
    prefix_run(line, "sk-", |c| alnum(c) || c == '_' || c == '-', 20)
}

fn github(line: &str) -> bool {
    ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"]
        .iter()
        .any(|p| prefix_run(line, p, alnum, 30))
        || prefix_run(line, "github_pat_", |c| alnum(c) || c == '_', 20)
}

fn slack(line: &str) -> bool {
    ["xoxa-", "xoxb-", "xoxp-", "xoxr-", "xoxs-"]
        .iter()
        .any(|p| prefix_run(line, p, |c| alnum(c) || c == '-', 10))
}

fn aws(line: &str) -> bool {
    prefix_run(
        line,
        "AKIA",
        |c| c.is_ascii_digit() || c.is_ascii_uppercase(),
        16,
    )
}

fn google(line: &str) -> bool {
    prefix_run(line, "AIza", |c| alnum(c) || c == '_' || c == '-', 35)
}

fn npm(line: &str) -> bool {
    line.match_indices("_authToken")
        .any(|(i, p)| line[i + p.len()..].trim_start().starts_with('='))
}

fn private_key(line: &str) -> bool {
    // `BEGIN [A-Z ]*PRIVATE KEY`: the run of capitals and spaces after `BEGIN `
    // holds `PRIVATE KEY`.
    line.match_indices("BEGIN ").any(|(i, p)| {
        let run: String = line[i + p.len()..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || *c == ' ')
            .collect();
        run.contains("PRIVATE KEY")
    })
}

/// A matcher for one line.
type Matcher = fn(&str) -> bool;

/// The token patterns: a name for messages and a matcher for one line.
pub(super) const TOKENS: [(&str, Matcher); 7] = [
    ("API key (sk-)", openai),
    ("GitHub token", github),
    ("Slack token", slack),
    ("AWS access key", aws),
    ("Google API key", google),
    ("npm auth token", npm),
    ("private key", private_key),
];

/// True when the line holds `/Users/<name>` with a valid first name character.
pub(super) fn machine_path(line: &str) -> bool {
    line.match_indices("/Users/").any(|(i, p)| {
        line[i + p.len()..]
            .chars()
            .next()
            .is_some_and(|c| alnum(c) || c == '_')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(name: &str, line: &str) -> bool {
        TOKENS.iter().any(|(n, f)| *n == name && f(line))
    }

    #[test]
    fn matches_tokens() {
        assert!(hit("API key (sk-)", "key=sk-abcdefghijklmnopqrst"));
        assert!(!hit("API key (sk-)", "sk-short"));
        assert!(hit("GitHub token", &format!("ghp_{}", "a".repeat(30))));
        assert!(hit(
            "GitHub token",
            &format!("github_pat_{}", "a_".repeat(10))
        ));
        assert!(hit("Slack token", "xoxb-1234567890"));
        assert!(hit("AWS access key", "AKIAABCDEFGHIJKLMNOP"));
        assert!(!hit("AWS access key", "AKIAabcdefghijklmnop"));
        assert!(hit("Google API key", &format!("AIza{}", "x".repeat(35))));
        assert!(hit("npm auth token", "//r/:_authToken = x"));
        assert!(hit("private key", "-----BEGIN RSA PRIVATE KEY-----"));
        assert!(hit("private key", "-----BEGIN PRIVATE KEY-----"));
        assert!(!hit("private key", "-----BEGIN PUBLIC KEY-----"));
    }

    #[test]
    fn matches_machine_paths() {
        assert!(machine_path("cd /Users/max/x"));
        assert!(!machine_path("cd /Users/"));
        assert!(!machine_path("cd ~/x"));
    }
}
