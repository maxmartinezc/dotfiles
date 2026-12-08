//! How printed text looks: what a piece of text is (a title, fine, needing
//! attention, a problem), and the finishing touches applied as lines print
//! (colors kept or dropped, the home folder shown as `~`).
//!
//! Presenters mark text with [`title`], [`ok`], [`attention`] and [`problem`];
//! the marks are terminal color codes, which [`Look::render`] keeps only for a
//! terminal that wants them.

const RESET: &str = "\x1b[0m";

fn paint(code: &str, text: &str) -> String {
    format!("\x1b[{code}m{text}{RESET}")
}

/// A section title.
#[must_use]
pub fn title(text: &str) -> String {
    paint("1", text)
}

/// Something that is as it should be.
#[must_use]
pub fn ok(text: &str) -> String {
    paint("32", text)
}

/// Something that needs the user's attention.
#[must_use]
pub fn attention(text: &str) -> String {
    paint("33", text)
}

/// Something that is wrong.
#[must_use]
pub fn problem(text: &str) -> String {
    paint("31", text)
}

/// How many columns a section's rule takes, its title included.
const RULE: usize = 60;

/// A section's first line: its title in a rule, such as `── Status ─────`.
#[must_use]
pub fn section(text: &str) -> String {
    let rest = RULE.saturating_sub(plain(text).chars().count() + 4).max(2);
    format!("── {} {}", title(text), "─".repeat(rest))
}

/// Removes the color marks from `line`.
#[must_use]
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            // Skip `[`, the numbers and `;`, through the final `m`.
            for d in chars.by_ref() {
                if d == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// How lines are finished as they print.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    /// Keep colors on standard output.
    pub color_out: bool,
    /// Keep colors on standard error.
    pub color_err: bool,
    /// The home folder, shown as `~`.
    pub home: Option<String>,
}

impl Look {
    /// `line` as it prints: colors kept or dropped, the home folder as `~`.
    #[must_use]
    pub fn render(&self, line: &str, stderr: bool) -> String {
        let color = if stderr {
            self.color_err
        } else {
            self.color_out
        };
        let line = if color { line.to_string() } else { plain(line) };
        match self.home.as_deref() {
            Some(home) => tilde(&line, home),
            None => line,
        }
    }
}

/// Whether `c` can be part of a path name.
fn in_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '/')
}

/// Whether `text` ends with a color mark, such as `\x1b[32m`.
fn ends_with_mark(text: &str) -> bool {
    text.rfind("\x1b[").is_some_and(|at| {
        let mark = &text[at + 2..];
        mark.ends_with('m')
            && mark[..mark.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit() || c == ';')
    })
}

/// `line` with each whole path at or under `home` starting with `~` instead.
#[must_use]
pub fn tilde(line: &str, home: &str) -> String {
    let home = home.trim_end_matches('/');
    if home.is_empty() {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(home) {
        let (before, from) = rest.split_at(at);
        let after = &from[home.len()..];
        let starts = !before.chars().next_back().is_some_and(in_name) || ends_with_mark(before);
        let ends = after.chars().next().is_none_or(|c| c == '/' || !in_name(c));
        out.push_str(before);
        out.push_str(if starts && ends { "~" } else { home });
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_drops_the_marks() {
        let line = format!("{} and {}", title("Status"), problem("broken"));
        assert_eq!(plain(&line), "Status and broken");
        assert_eq!(plain("no marks"), "no marks");
    }

    #[test]
    fn section_titles_sit_in_a_rule() {
        let line = plain(&section("Status"));
        assert!(line.starts_with("── Status ──"), "{line}");
        assert_eq!(line.chars().count(), RULE);
        let long = plain(&section(&"x".repeat(70)));
        assert!(long.ends_with(" ──"), "{long}");
    }

    #[test]
    fn tilde_shortens_whole_home_paths_only() {
        let home = "/Users/me";
        assert_eq!(tilde("/Users/me/.dotfiles: ok", home), "~/.dotfiles: ok");
        assert_eq!(tilde("cd /Users/me", home), "cd ~");
        assert_eq!(tilde("(was /Users/me/a)", home), "(was ~/a)");
        assert_eq!(tilde("/Users/meg/a", home), "/Users/meg/a");
        assert_eq!(tilde("/private/Users/me/a", home), "/private/Users/me/a");
        assert_eq!(tilde("/tmp/x", home), "/tmp/x");
    }

    #[test]
    fn render_keeps_colors_only_where_wanted() {
        let look = Look {
            color_out: true,
            color_err: false,
            home: Some("/Users/me".into()),
        };
        let line = ok("/Users/me/a");
        assert_eq!(look.render(&line, false), ok("~/a"));
        assert_eq!(look.render(&line, true), "~/a");
        assert_eq!(Look::default().render(&line, false), "/Users/me/a");
    }
}
