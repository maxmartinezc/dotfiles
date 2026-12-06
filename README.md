# dotfiles

A single binary that links a dotfiles repository into your macOS home folder and keeps it
set up. This repository holds only the tool: your settings live in your own repository,
described by a [`dotfiles.toml`](docs/manifest.md) at its root.

```sh
cargo install --git https://github.com/maxmartinezc/dotfiles dotfiles
```

`cargo install` puts the binary in `~/.cargo/bin`; make sure that is on your `PATH`.

## Getting started

Starting from nothing:

1. Create an empty repository on GitHub (a README or LICENSE is fine), for example
   `my-dotfiles`.
2. `dotfiles init https://github.com/<you>/my-dotfiles`. It clones the repository into
   `~/.dotfiles` (the live checkout) and, since there is no `dotfiles.toml` yet, writes and
   commits a starter one.
3. `dotfiles link ~/.zshrc ~/.config/nvim` for each file or folder to keep. It moves them into
   the repository at the same path (`.zshrc`, `.config/nvim`; choose another with `--as`),
   links them back, adds their `[[link]]` entries, and commits. It refuses anything that looks
   like a secret, anything under `~/.ssh`, links, and folders that hold their own Git
   repository. Files that `.gitignore` leaves out are neither committed nor checked.
   Preview with `--dry-run`: for a folder it lists every file it will commit, so you can
   add what should stay out (caches, lock files) to `.gitignore` first.
4. Optionally edit `dotfiles.toml` by hand for tools, setup steps, and reminders
   ([reference](docs/manifest.md)), then commit. To install your Homebrew packages on
   every Mac, see [Your Homebrew packages](#your-homebrew-packages).
5. `dotfiles sync` shares your work: it commits this Mac's changes, brings in what your other
   Macs pushed, and pushes, after one `y` (see [Syncing](#syncing)).

To stop managing a file, `dotfiles unlink ~/.zshrc` does the reverse of `link`: it moves the
file back over its link, removes its `[[link]]` entry, and commits. It refuses while a step
or check rule still uses the file. Your other Macs keep their link to the removed file
after `update`; delete it there by hand.

## Setting up a new Mac

`dotfiles` keeps your own settings in step across your Macs. On a new one:

1. Install what your `[[tool]]` entries expect but no step installs, such as apps with
   their own installers. `install` stops with your hint if a required one is missing.
2. Install Rust (`brew install rust`) and `dotfiles` (see the top of this page).
3. `dotfiles init https://github.com/<you>/my-dotfiles`: it clones into `~/.dotfiles`,
   links everything, runs your setup steps, and installs the watcher.
4. `dotfiles status` lists what is left to do by hand (your `[[todo]]` entries).

From then on, `dotfiles sync` keeps it in step with your other Macs.

## Syncing

`dotfiles sync` does the whole round in one go:

1. Lists what it will do: the uncommitted changes to commit, the commits your other Macs
   pushed to bring in, and what it will push. Nothing happens until you answer `y`.
2. Commits every change. It suggests a message from the changed paths: press Enter to use
   it, or type your own. It refuses, before doing anything, if a change holds something
   that looks like a secret.
3. Brings in the other Macs' commits and installs them (new links, setup steps), like
   `dotfiles update`. If they conflict with your changes, it undoes the merge and stops;
   your commit stays on this Mac and nothing is pushed.
4. Pushes.

`dotfiles update` only brings in, and refuses while there are uncommitted changes.

## Your Homebrew packages

Your `Brewfile` is not in your home folder, so `link` does not adopt it. Write it from what
is installed, and add the step that installs it:

```sh
brew bundle dump --file ~/.dotfiles/Brewfile
```

```toml
[[step]]
name = "Homebrew packages"
kind = "brew-bundle"
file = "Brewfile"
```

Run `dotfiles sync` to commit and share both. On each Mac, `install` runs `brew bundle` for any
missing package and never upgrades. After installing something new, run the dump again
with `--force` to refresh the file.

## Commands

| command                  | what it does                                                                 |
|--------------------------|------------------------------------------------------------------------------|
| `init URL`               | clone your repository into `~/.dotfiles` (the live checkout), then `install` |
| `link PATH...`           | move files from home into the repository, link them back, and commit         |
| `unlink PATH...`         | move linked files back into home, drop their entries, and commit             |
| `sync`                   | commit this Mac's changes, bring in the others', push; after one `y`         |
| `install`                | link every `[[link]]`, run the `[[step]]` entries, install the watcher       |
| `update`                 | pull the default branch into the live checkout, then install                 |
| `status`                 | what is set up on this Mac, its uncommitted changes, and what is left to do  |
| `diff [PATH...]`         | this Mac's uncommitted changes, all or for `~/` or repository paths          |
| `check`                  | audit the repository (manifest, secrets, READMEs; notes home paths); read-only |
| `watch [on\|off\|30m..8h]` | manage the watcher; with no value, show it                                   |

Options: `--repo DIR`, `--dry-run` (install, init, watch, link, unlink), `--as PATH` (link),
`--no-watcher` (install, init),
`--deps` (install, update), and `--home DIR` for isolated testing. Run `dotfiles help`.

The repository is `--repo`, else `$DOTFILES_REPO`, else the nearest folder above the
current one that holds `dotfiles.toml`, else `~/.dotfiles`. So inside a development clone,
`dotfiles check` and `dotfiles install --dry-run` work on that clone.

## Live checkout and development copies

The **live checkout** is `~/.dotfiles`: your live files are symlinks into it, so edits that
apps make to a linked file change that clone. A real `install`, `update`, or watcher change
runs only there; any other clone is a development copy where a dry run, `status`, and
`check` work but nothing live changes. The live checkout stays on the default branch. Edits
that apps make show up as uncommitted changes (the watcher tells you). `dotfiles status`
lists them and `dotfiles diff` shows them, all or for one path such as
`dotfiles diff ~/.claude/settings.json`. `dotfiles sync` commits and shares them (discard
what you do not want first, with `git -C ~/.dotfiles checkout -- PATH`). Nothing is
committed or pushed without your confirmation. `dotfiles update` brings in what your other Macs pushed: it refuses if the
live checkout has uncommitted changes (and says how to keep or discard them), fetches,
fast-forwards or merges the default branch, and installs.

## What install does

1. Stops if a required `[[tool]]`, or a command a step needs (`brew`, `npm`, `sh`, or its
   `requires`), is missing. Nothing is changed.
2. Links every entry. Anything in the way is saved under `~/.dotfiles-backup/`; a link that
   points into another dotfiles checkout is repointed. Every link is verified, and a failure
   rolls back everything this run changed.
3. Runs the setup steps in order (real home only). After `update`, only the steps whose
   watched files changed run, unless `--deps`.
4. Installs the watcher, then prints the `status` view. Exits 1 if a step failed or
   something is not set up, 2 on usage errors.

It is idempotent: a second run reports everything as already linked.

## The watcher

A launchd agent, `local.dotfiles.watcher`, runs `dotfiles watch run` at login and then every
hour (or the manifest's `[watcher] default`, or your choice). It notifies when the live
checkout has uncommitted changes, unpushed commits, or `check` problems, once per distinct
state. It reads local Git state only: no fetch, no commits, no pushes.

```sh
dotfiles watch          # show the saved choice and whether the agent is loaded
dotfiles watch 3h       # 30m, 1h, 3h, 5h, or 8h
dotfiles watch off      # remove the agent and remember that
dotfiles watch on
```

The choice is stored in `~/.local/state/dotfiles-watch/preference`. The agent runs the
`dotfiles` binary itself, so macOS lists it as a background item named `dotfiles`; allow it
under System Settings, General, Login Items & Extensions if no notification appears. Try a
check by hand with `dotfiles watch run --dry-run`.

## Layout

A Cargo workspace with two crates: a functional core of pure rules, and the command that does
the I/O. `AGENTS.md` has the rules and how they are enforced.

- `crates/core`: pure rules: the manifest and its validation, link planning, the audit,
  step decisions, the watcher's choices and plist, status and the to-do list. No I/O.
- `crates/cli`: the `dotfiles` binary:
  - `commands/`: one file per command: read the state, ask the core, act.
  - `system/`: files, links, backups, Git, and the watcher's files, used directly.
  - `external/`: Homebrew, npm, setup scripts, launchd, notifications and PATH lookups,
    the only traits, so tests can use fakes.
  - `present/`: all wording. `args/`, `outcome.rs`, `help.txt`, and `main.rs`, which only
    wires things together.
- `docs/manifest.md`: the `dotfiles.toml` reference.

Develop with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
and `cargo test --workspace`.
