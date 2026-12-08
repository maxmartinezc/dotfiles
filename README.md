# dotfiles

A single binary that links a dotfiles repository into your macOS home folder and keeps it
set up. This repository holds only the tool: your settings live in your own repository,
described by a [`dotfiles.toml`](docs/manifest.md) at its root.

## Installing

Each release has a ready-to-run binary for both Apple Silicon and Intel Macs. Install it with:

```sh
curl -fsSL https://raw.githubusercontent.com/maxmartinezc/dotfiles/master/install.sh | sh
```

It downloads the latest release, checks its checksum, and puts `dotfiles` in
`~/.local/bin` (make sure that is on your `PATH`). Run it again to upgrade.
`DOTFILES_VERSION=v0.1.3` installs a given release, and `DOTFILES_BIN_DIR` another folder,
for example: `curl -fsSL …/install.sh | DOTFILES_VERSION=v0.1.3 sh`.

`dotfiles version` shows the version you have; [CHANGELOG.md](CHANGELOG.md) lists what each
release changed, and the
[releases page](https://github.com/maxmartinezc/dotfiles/releases) what the latest one brings
before upgrading.

To build from source instead: `cargo install --path crates/cli --root ~/.local` in a clone.

## Getting started

Starting from nothing:

1. Create an empty repository on GitHub (or any Git host; a README or LICENSE is fine), for
   example `my-dotfiles`. It is where your settings are kept.
2. `dotfiles init https://github.com/<you>/my-dotfiles`. It downloads the repository into
   `~/.dotfiles` and, since there is no `dotfiles.toml` yet, adds a starter one.
3. `dotfiles link ~/.zshrc ~/.config/nvim` for each file or folder to keep. It moves them into
   `~/.dotfiles` at the same path (`.zshrc`, `.config/nvim`; choose another with `--as`),
   links them back, and adds their `[[link]]` entries. It refuses anything that looks like a
   secret, anything under `~/.ssh`, links, and folders that hold their own Git repository.
   Files that `.gitignore` leaves out are neither saved nor checked. Preview with
   `--dry-run`: for a folder it lists every file it will save, so you can add what should
   stay out (caches, lock files) to `.gitignore` first.
4. Optionally edit `dotfiles.toml` by hand for tools, setup steps, and reminders
   ([reference](docs/manifest.md)). To install your Homebrew packages too, see
   [Your Homebrew packages](#your-homebrew-packages).
5. `dotfiles sync` saves all of it to your repository, after one `y` (see
   [Syncing](#syncing)).

Some apps save a file by writing a new one over it, which replaces a link to that file with a
regular file. `status` then says so, and `repair` would put the repository's copy back and
set yours aside. For such an app, link its folder instead, for example
`dotfiles link ~/.config/app`: saves inside a linked folder keep landing in the repository.
Linking a folder takes in the entries already linked inside it; where an app replaced one,
your newer file is kept and the repository's older copy goes to `~/.dotfiles-backup/`.

To stop managing a file, `dotfiles unlink ~/.zshrc` does the reverse of `link`: it moves the
file back over its link and removes its `[[link]]` entry. It refuses while a step or check
rule still uses the file.

## Setting up a new Mac

Your repository is all a new (or wiped) Mac needs:

1. Install what your `[[tool]]` entries expect but no step installs, such as apps with
   their own installers. `init` stops with your hint if a required one is missing.
2. Install `dotfiles` (see [Installing](#installing)).
3. `dotfiles init https://github.com/<you>/my-dotfiles`: it downloads it into `~/.dotfiles`,
   links everything, runs your setup steps, and sets up the watcher.
4. `dotfiles status` lists what is left to do by hand (your `[[todo]]` entries).

After that, `sync` is the everyday command, and `dotfiles repair` puts things right when
`status` says something is not set up (a link an app replaced, a failed step), or after you
edit `dotfiles.toml` by hand.

## Syncing

Apps edit your linked files, and `link` and `unlink` change `~/.dotfiles`. `dotfiles status`
lists what is not saved to your repository yet, and `dotfiles diff` shows it, all or for one
path such as `dotfiles diff ~/.claude/settings.json`. Then:

- `dotfiles sync` saves it. It lists the files first and does nothing until you answer `y`.
  It asks you to describe the change, suggesting a description from the file names (press
  Enter to use it). It refuses, before doing anything, if a file looks like a secret. If
  the repository has something this Mac does not (an edit on the website, or another Mac),
  it brings that in and sets it up (new links, setup steps) in the same go.
- `dotfiles discard` throws edits away instead, all or for some paths, after a `y`. What
  `link` and `unlink` did stays.

If the same lines of a file changed both on this Mac and in the repository, `sync`
stops without losing anything and say how to combine them.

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

Run `dotfiles sync` to save both. `repair` (and `sync`, when the Brewfile changed) runs `brew bundle` for any
missing package and never upgrades. After installing something new, run the dump again
with `--force` to refresh the file.

## Commands

| command                  | what it does                                                                 |
|--------------------------|------------------------------------------------------------------------------|
| `init URL`               | set up a new Mac: download your repository into `~/.dotfiles`, then `repair` |
| `link PATH...`           | move files from home into the repository and link them back                |
| `unlink PATH...`         | move linked files back into home and drop their entries                    |
| `sync`                   | save this Mac's changes to the repository, bring in what is new; one `y`  |
| `discard [PATH...]`      | throw away edits not saved yet, all or for some paths; one `y`            |
| `repair`                 | make this Mac match the repository: links, every `[[step]]`, the watcher   |
| `status [--links]`       | what is set up on this Mac, what is not saved yet, and what is left to do  |
| `diff [PATH...]`         | what is not saved yet, all or for `~/` or repository paths                 |
| `check`                  | audit the repository (manifest, secrets, READMEs; notes home paths); read-only |
| `watch [on\|off\|30m..8h]` | manage the watcher; with no value, show it                                 |

Options: `--repo DIR`, `--dry-run` (repair, init, watch, link, unlink), `--as PATH` (link),
`--no-watcher` (repair, init), `--links` (status: list every linked file), and `--home DIR`
for isolated testing. Run `dotfiles help`.

In a terminal, output uses colors: green for what is fine, yellow for what needs you, red
for what is wrong. Piped output is plain text; set `NO_COLOR=1` to turn colors off.

The repository is `--repo`, else `$DOTFILES_REPO`, else the nearest folder above the
current one that holds `dotfiles.toml`, else `~/.dotfiles`. So inside a development clone,
`dotfiles check` and `dotfiles repair --dry-run` work on that clone.

## `~/.dotfiles` and other copies

Your live files are links into `~/.dotfiles`, so a real `init`, `repair`, `link`,
`unlink`, `sync`, `discard`, or watcher change runs only there. Any other copy of the
repository (one you develop in, say) is a development copy where a dry run, `status`,
`check`, and `diff` work but nothing live changes. Nothing is saved to your repository
without your `y`.

Under the hood `~/.dotfiles` is a plain Git clone on the repository's default branch:
`sync` commits, fetches, merges, and pushes. You can always use Git there
directly.

## What repair does

1. Stops if a required `[[tool]]`, or a command a step needs (`brew`, `npm`, `sh`, or its
   `requires`), is missing. Nothing is changed.
2. Links every entry. Anything in the way is saved under `~/.dotfiles-backup/`; a link that
   points into another dotfiles checkout is repointed. Every link is verified, and a failure
   rolls back everything this run changed.
3. Runs the setup steps in order (real home only). When `sync` runs it after bringing
   something in, only the steps whose watched files changed run.
4. Sets up the watcher, then prints the `status` view. Exits 1 if a step failed or
   something is not set up, 2 on usage errors.

It is idempotent: a second run reports everything as already linked.

## The watcher

A launchd agent, `local.dotfiles.watcher`, runs `dotfiles watch run` at login and then every
hour (or the manifest's `[watcher] default`, or your choice). It notifies when something
is not saved to your repository yet, or `check` finds problems, once per distinct state. It
only looks at `~/.dotfiles`: it never downloads, saves, or changes anything.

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
and `cargo test --workspace`; CI runs the same on every pull request.

## Releasing

Releases are driven by [Knope](https://knope.tech) and change files:

1. A pull request with a change users notice adds a file under `.changeset/` (with Knope
   installed, `knope document-change` writes it):

   ```md
   ---
   default: minor
   ---

   # Short summary for the changelog
   ```

   `patch` for fixes, `minor` for new features, `major` for changes that break something.
2. Once it is merged into `master`, the *Release* workflow opens (or updates) the
   `chore: prepare release` pull request, which bumps the version and writes `CHANGELOG.md`.
3. Merging that pull request runs *Release* again, which this time builds one universal
   macOS binary (on Linux, with `cargo-zigbuild`) and publishes it, with its checksum, as
   the GitHub release of the new version.

*Release* runs once per merge into `master` and does one of the two. CI checks every pull
request except the release one: its commit says `[skip ci]`, since it only bumps the version
of code that already passed. Merge the release pull request with "Create a merge commit":
a squash merge would carry `[skip ci]` into `master` and skip the release itself.

The workflows use the built-in `GITHUB_TOKEN`; the repository needs "Allow GitHub Actions to
create and approve pull requests" under Settings, Actions, General.
