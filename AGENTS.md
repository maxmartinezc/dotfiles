# Working in this repository

This repository is the `dotfiles` tool: a Rust binary that links a dotfiles repository
into the home folder and keeps it set up. It holds **no personal settings**. The owner's
settings live in a separate repository (local development clone `~/Git/my-dotfiles`)
described by its `dotfiles.toml`. Read this file, `README.md`, and `docs/manifest.md`
before editing. Behaviour that differs per person belongs in the manifest format, never
in the code: no personal app names, user names, or machine paths.

## Architecture: functional core, imperative shell

The tool is mostly I/O: links, Git, Homebrew, launchd. So it keeps its rules pure and does
the I/O directly, with traits only where tests cannot run the real thing. Two crates:

```text
crates/cli (dotfiles)  ->  crates/core (dotfiles-core)
```

| Crate / folder | Holds | Must not |
| --- | --- | --- |
| `core` | Every decision: the manifest and its validation, link planning, the audit and its findings, the step decision, the watcher's choice and plist, intervals, what `link` may adopt and where, which entry `unlink` removes, the starter manifest, status, problems and the to-do list. Plain data and pure functions. | Depend on any other crate of ours; do I/O. |
| `cli/commands/` | One file per command, straight-line: read the state, ask `core`, act, hand results to `present`. `Ctx` carries the place and the outside programs. | Decide anything itself: every "should this happen" is a `core` function. |
| `cli/system/` | Real files, links, backups, Git, plists, and the watcher's files, used directly (no traits). | Decide anything; print. |
| `cli/external/` | The only traits: `Homebrew`, `Npm`, `Scripts`, `Launchd`, `Notifier`, `Tools`, `Prompt`, with the real implementation and in-memory `fakes`. `Launchd`'s `Unmanaged` stands in on an alternate home. | Grow a trait for something a test can run for real on a temporary folder. |
| `cli/present/` | All wording, and the exit codes of errors. | Hold rules. |
| `cli/main.rs` | The composition root: parse, find the folders, pick the outside programs, run, exit. | Run a command's steps itself. |

`crates/core/clippy.toml` bans file, process, environment, clock and console access in the
core. Never weaken it to make code fit: move the code to `cli`, and pass the facts in.

Commands write into one `Outcome`. The one `main` makes is live and prints each line as it
is added, so a line such as "Installing missing Homebrew packages" appears before
Homebrew's own output; outcomes built anywhere else, and in tests, keep their lines.

## Rules for the code

- One responsibility per file. Split a file past about 300 lines or a function past
  about 50. No `utils`/`helpers`/`common` catch-all modules, no god file.
- Errors are typed (`ManifestError`, `PathError`, the audit's `FindingKind`, and `Error`
  in `cli/error.rs`); `cli/present` words them and `Error::is_usage` picks exit 2.
- No `unwrap`, `expect`, `panic!`, `todo!` or `unimplemented!` outside tests (enforced by
  the workspace lints). No `unsafe`.
- Every public item has a doc comment saying what it is or does, not how.
- Add an external crate only when it removes real code, and say why in the change.
  Current policy: `toml` and `serde` (core: parsing the manifest by hand would be far
  larger), `jiff` (cli only: the local time in backup folder names); dev: `tempfile`.
  No `regex` (the audit's matchers are hand-written) and no `clap` (arguments are parsed by
  hand to keep the exact messages). Git, Homebrew, npm, launchctl and osascript are
  external commands.
- macOS only for now; the `external` traits leave room for Linux implementations.

## Tests

- `core`: unit tests in the same file (or a `tests.rs` beside it), no fakes needed.
- `cli/system`: tests against a real temporary folder and real Git in a scratch repository.
- `cli/commands/tests.rs`: commands on a "real" home made of temporary folders, with the
  `external` fakes: the setup steps, launchd, and notifications, which the end-to-end tests
  must not run.
- `crates/cli/tests/`: end-to-end tests of the built binary, on scratch homes (`--home`) and
  repositories.

Write the failing test first. Before reporting any change, run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For behaviour changes, also run the binary against the config repository: `dotfiles check`,
`install --dry-run`, and an `install --home DIR` run plus a repeat run on a scratch home.
Use the host Rust (Homebrew). Do not install or remove toolchains without asking.
CI pins the same Rust as `rust-version` in `Cargo.toml` (`dtolnay/rust-toolchain@1.99` in
`.github/workflows/`); when the host Rust moves on, bump both together and fix the new
lints in that change.

A change users notice adds a change file under `.changeset/` (`default: patch`, `minor`,
or `major`, then a `# summary`); see "Releasing" in the README. CI and the release
workflows live in `.github/workflows/`, the release settings in `knope.toml`.

## Safety

- Never run a real `install`, `update`, `init`, `link`, `unlink`, `sync`, `discard`, or watcher change on the owner's home, and
  never touch `~/.dotfiles` (the live checkout). Tests must use `--home` or a scratch `HOME`
  and must not load launchd agents.
- Keep the backup, rollback, and live-checkout guarantees intact.

## Git

- Never commit or push on your own initiative; only when the owner asks in that
  conversation.
- Commit messages have no co-author line: no `Co-Authored-By` trailer and no agent
  attribution.
- mustr, the AI Software Factory, is a separate Herdr plugin and is not part of this
  repository.
