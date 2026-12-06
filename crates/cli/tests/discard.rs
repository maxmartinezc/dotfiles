//! `discard`: throw away changes not saved to the repository, after a yes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::fs;

use common::{Fixture, git, link, output, start, stdout, write};

#[test]
fn discard_throws_away_changes_after_a_yes() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    let h = home.to_str().unwrap().to_string();
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".config/app/a.conf"), "a\n");
    let paths = [home.join(".zshrc"), home.join(".config/app")];
    assert!(link(&f, &[&paths[0], &paths[1]], &[]).status.success());
    let discard = |args: &[&str], input: &str| {
        let mut all = vec!["discard"];
        all.extend(args);
        all.extend(["--home", h.as_str()]);
        f.run_with_input(&all, input)
    };

    write(&home.join(".zshrc"), "export A=2\n");
    write(&home.join(".config/app/a.conf"), "changed\n");
    write(&home.join(".config/app/new.conf"), "n\n");

    let declined = discard(&[paths[0].to_str().unwrap()], "n\n");
    assert!(declined.status.success(), "{}", output(&declined));
    let text = stdout(&declined);
    assert!(
        text.contains("To throw away (1 change):\n  modified  .zshrc"),
        "{text}"
    );
    assert!(text.contains("Throw them away? [y/N]"), "{text}");
    assert!(text.contains("Nothing was changed."), "{text}");
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "export A=2\n");

    let one = discard(&[paths[0].to_str().unwrap()], "y\n");
    assert!(one.status.success(), "{}", output(&one));
    assert!(
        stdout(&one).contains("Threw away 1 change."),
        "{}",
        output(&one)
    );
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "export A=1\n");
    assert_eq!(
        fs::read_to_string(paths[1].join("a.conf")).unwrap(),
        "changed\n"
    );

    let all = discard(&[], "y\n");
    assert!(
        stdout(&all).contains("Threw away 2 changes."),
        "{}",
        output(&all)
    );
    assert_eq!(fs::read_to_string(paths[1].join("a.conf")).unwrap(), "a\n");
    assert!(!paths[1].join("new.conf").exists());
    assert!(git(&live, &["status", "--porcelain"]).is_empty());
    // What link recorded stays: discard only throws away edits.
    assert!(fs::read_link(&paths[0]).is_ok());

    let nothing = discard(&[], "");
    assert!(
        stdout(&nothing).contains("Nothing to throw away."),
        "{}",
        output(&nothing)
    );
}
