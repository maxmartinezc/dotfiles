//! Seeing what is not saved to the repository yet: `status` lists it, `diff`
//! shows it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use std::path::Path;

use common::{Fixture, link, output, start, stderr, stdout, write};

fn run(f: &Fixture, live: &Path, command: &str, paths: &[&Path]) -> std::process::Output {
    let home = f.home();
    let mut args = vec![command];
    args.extend(paths.iter().map(|p| p.to_str().unwrap()));
    args.extend([
        "--home",
        home.to_str().unwrap(),
        "--repo",
        live.to_str().unwrap(),
    ]);
    f.run(&args)
}

#[test]
fn status_lists_local_changes_and_diff_shows_them() {
    let f = Fixture::new();
    let (_, live) = start(&f);
    let home = f.home();
    let profile = home.join("Library/Application Support/App/profile.json");
    write(&home.join(".zshrc"), "export A=1\n");
    write(&home.join(".config/app/a.conf"), "a\n");
    write(&profile, "{}\n");
    let paths = [
        home.join(".zshrc"),
        home.join(".config/app"),
        profile.clone(),
    ];
    assert!(
        link(&f, &[&paths[0], &paths[1], &paths[2]], &[])
            .status
            .success()
    );

    // Linked but not saved yet: status lists the new files.
    let recorded = run(&f, &live, "status", &[]);
    assert!(
        stdout(&recorded).contains("4 changes not saved yet"),
        "{}",
        output(&recorded)
    );
    let saved = f.run_with_input(&["sync", "--home", home.to_str().unwrap()], "y\n");
    assert!(saved.status.success(), "{}", output(&saved));
    let clean = run(&f, &live, "status", &[]);
    assert!(
        stdout(&clean).contains("up to date with my-dotfiles"),
        "{}",
        output(&clean)
    );
    assert!(
        !stdout(&clean).contains("Not saved to"),
        "{}",
        output(&clean)
    );
    let nothing = run(&f, &live, "diff", &[]);
    assert!(nothing.status.success(), "{}", output(&nothing));
    assert!(
        stdout(&nothing).contains("No changes: everything here is saved to my-dotfiles."),
        "{}",
        output(&nothing)
    );

    // Edits through the links land in the repository.
    write(&home.join(".zshrc"), "export A=2\n");
    write(&home.join(".config/app/new.conf"), "n\n");
    write(&profile, "{\"a\": 1}\n");
    let st = run(&f, &live, "status", &[]);
    let text = stdout(&st);
    // Piped: plain text, and the home folder shown as `~`.
    assert!(!text.contains('\x1b'), "{text}");
    assert!(
        text.contains(" ~/.dotfiles: 3 changes not saved yet"),
        "{text}"
    );
    assert!(
        text.contains("── Not saved to my-dotfiles yet (see them: dotfiles diff) ──"),
        "{text}"
    );
    assert!(text.contains("\n  modified  .zshrc\n"), "{text}");
    assert!(
        text.contains("\n  new       .config/app/new.conf\n"),
        "{text}"
    );
    assert!(
        text.contains("\n  modified  Library/Application Support/App/profile.json\n"),
        "{text}"
    );

    let all = run(&f, &live, "diff", &[]);
    assert!(all.status.success(), "{}", output(&all));
    let text = stdout(&all);
    assert!(
        text.contains("-export A=1") && text.contains("+export A=2"),
        "{text}"
    );
    assert!(text.contains("+{\"a\": 1}"), "{text}");
    assert!(
        text.contains("New files, not shown above:\n  .config/app/new.conf"),
        "{text}"
    );

    // One file, by its home path or its repository path.
    for path in [home.join(".zshrc"), live.join(".zshrc")] {
        let one = run(&f, &live, "diff", &[&path]);
        let text = stdout(&one);
        assert!(text.contains("+export A=2"), "{path:?}: {}", output(&one));
        assert!(!text.contains("profile.json"), "{path:?}: {text}");
        assert!(!text.contains("new.conf"), "{path:?}: {text}");
    }
    let folder = run(&f, &live, "diff", &[&home.join(".config/app")]);
    let text = stdout(&folder);
    assert!(!text.contains("export"), "{text}");
    assert!(text.contains("  .config/app/new.conf"), "{text}");

    // A path dotfiles does not manage.
    write(&home.join(".bashrc"), "x\n");
    let other = run(&f, &live, "diff", &[&home.join(".bashrc")]);
    assert_eq!(other.status.code(), Some(2), "{}", output(&other));
    assert!(
        stderr(&other).contains("not linked by dotfiles.toml"),
        "{}",
        output(&other)
    );
}
