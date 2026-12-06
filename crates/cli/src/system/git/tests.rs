use super::*;
use std::process::Command;

fn run(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "git {args:?}");
}

#[test]
fn reads_and_commits_in_a_real_repository() -> std::io::Result<()> {
    let t = tempfile::tempdir()?;
    let repo = t.path();
    run(repo, &["init", "-q", "-b", "master"]);
    fs::write(repo.join("a"), "1")?;
    run(repo, &["add", "a"]);
    run(repo, &["commit", "-qm", "one"]);
    let c = Git::new(repo);
    let before = c.head().unwrap_or_default();
    assert_eq!(c.branch().as_deref(), Some("master"));
    assert_eq!(c.default_branch(), "master");
    fs::write(repo.join("a"), "2")?;
    assert_eq!(c.dirty(), vec![" M a".to_string()]);
    run(repo, &["commit", "-qam", "two"]);
    assert_eq!(
        c.changed_since(&before, &["a".into()]),
        Some(vec!["a".into()])
    );
    assert_eq!(c.changed_since(&before, &["b".into()]), Some(Vec::new()));
    assert_eq!(c.unpushed(), Unpushed::Commits(0));
    fs::write(repo.join("b"), "1")?;
    run(
        repo,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "add",
            "b",
        ],
    );
    assert_eq!(c.log("HEAD").len(), 2);
    Ok(())
}
