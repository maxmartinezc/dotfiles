use super::*;

fn p(s: &str) -> Result<Args, String> {
    parse(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
}

#[test]
fn parses_commands_and_options() {
    assert_eq!(p("").map(|a| a.command), Ok(Command::Help));
    let a = p("repair --dry-run --home /tmp/h --repo /r").unwrap_or_else(|e| unreachable!("{e}"));
    assert!(a.dry_run);
    assert_eq!(a.home, Some(PathBuf::from("/tmp/h")));
    assert_eq!(
        p("watch 3h").map(|a| a.command),
        Ok(Command::Watch(WatchArg::Every(Interval::H3)))
    );
    assert_eq!(
        p("watch").map(|a| a.command),
        Ok(Command::Watch(WatchArg::Status))
    );
    assert_eq!(p("watch --dry-run").map(|a| a.dry_run), Ok(true));
}

#[test]
fn rejects_bad_usage() {
    assert!(p("--dry-run").is_err_and(|e| e.contains("choose a command")));
    assert!(p("status --dry-run").is_err_and(|e| e.contains("does not apply")));
    assert!(p("watch 2h").is_err());
    assert!(p("repair --home").is_err_and(|e| e.contains("needs a directory")));
    assert!(p("frob").is_err_and(|e| e.contains("unknown command")));
    assert!(p("init").is_err());
}

#[test]
fn parses_link_unlink_and_sync() {
    let a = p("link ~/.zshrc ~/.config/nvim --dry-run").unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(
        a.command,
        Command::Link(vec!["~/.zshrc".into(), "~/.config/nvim".into()])
    );
    assert!(a.dry_run);
    assert_eq!(
        p("link x --as shell/zshrc").map(|a| a.as_path),
        Ok(Some("shell/zshrc".into()))
    );
    assert!(p("link").is_err_and(|e| e.contains("needs a file")));
    assert_eq!(
        p("unlink ~/.zshrc").map(|a| a.command),
        Ok(Command::Unlink(vec!["~/.zshrc".into()]))
    );
    assert!(p("unlink ~/.zshrc --as x").is_err());
    assert!(p("repair --as x").is_err_and(|e| e.contains("does not apply")));
    assert_eq!(p("sync").map(|a| a.command), Ok(Command::Sync));
    assert!(p("sync --dry-run").is_err());
}

#[test]
fn parses_diff_with_or_without_paths() {
    assert_eq!(p("diff").map(|a| a.command), Ok(Command::Diff(Vec::new())));
    assert_eq!(
        p("diff ~/.zshrc --home h").map(|a| a.command),
        Ok(Command::Diff(vec!["~/.zshrc".into()]))
    );
    assert!(p("diff --dry-run").is_err());
    assert_eq!(
        p("discard ~/.zshrc --home h").map(|a| a.command),
        Ok(Command::Discard(vec!["~/.zshrc".into()]))
    );
}

#[test]
fn links_is_for_status_only() {
    let a = p("status --links").unwrap_or_else(|e| unreachable!("{e}"));
    assert!(a.links);
    assert!(p("repair --links").is_err_and(|e| e.contains("does not apply")));
    assert!(p("update").is_err_and(|e| e.contains("dotfiles sync")));
    assert!(p("install").is_err_and(|e| e.contains("dotfiles repair")));
}
