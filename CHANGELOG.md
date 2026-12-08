## 0.1.8 (2026-12-08)

### Fixes

#### Faster repair and sync, and a simpler codebase

`repair` no longer asks Homebrew and npm twice, and `sync` reads the repository's
default branch once. A few messages are clearer ("1 problem found", the `brewfiles`
field named in manifest errors, a failed starter commit in `init`). Support for
migrating from the old shell tool (its `com.dotfiles.repo-watch` agent and
`dotfiles.sh` checkouts) is removed.

## 0.1.7 (2026-12-08)

### Fixes

#### Every command opens with a header

Each command's output opens with its name in a rule (`── Sync ──`, `── Link (dry run) ──`)
with a blank line before and after, like `status`. `link` says in plain words what it moves
and links, and, for a folder, what happens to the files already linked inside it. `sync`
says what it saved before saying the repository is up to date.

## 0.1.6 (2026-12-08)

### Features

#### Files that apps save by replacing them

Some apps save a file by writing a new one over it, which turns its link into a regular
file. `status` now says so (instead of a plain "not linked") and suggests linking the
file's folder, which keeps working across the app's saves. `dotfiles link FOLDER` takes in
the entries already linked inside the folder, keeping the newer file an app wrote and
putting the repository's older copy in the backup. `repair` warns when it sets aside a file
that differs from the repository's copy, and says where it is and how to keep it.

## 0.1.5 (2026-12-08)

### Features

#### `repair` replaces `install`, `update` is gone, and `status --links`

`dotfiles install` is now `dotfiles repair`, so it is not confused with installing the
`dotfiles` binary: it makes this Mac match the repository (links, every setup step, the
watcher), and `status` points to it when something is not set up. `dotfiles update` is
gone, because `sync` already brings in and sets up what is new; with it goes `--deps`.
`dotfiles status --links` also lists every linked file.

## 0.1.4 (2026-12-08)

### Fixes

#### A clearer status view

`status` stands apart from the shell prompts: blank lines around it, and each section
opens with its bold title in a rule (`── Status ──`). It has colors for what is
fine (green), what needs you (yellow) and what is wrong (red), and the list of changes
lines up with the table. Each thing is said once. Paths in your home folder show as
`~/…` in every command. Colors appear only in a terminal; set `NO_COLOR` to turn them off.

## 0.1.3 (2026-12-07)

### Fixes

#### Document how to see a release before upgrading

The README's Installing section now shows how to read the latest release's notes
(`gh release view`) before running the install script again.

## 0.1.2 (2026-12-07)

### Fixes

#### Document how to check the installed version

The README's Installing section now says how to see which version is installed
(`dotfiles version`) and where to read what each release changed (`CHANGELOG.md`).

## 0.1.1 (2026-12-07)

### Features

#### Install from GitHub releases

Each release publishes ready-to-run binaries for Apple Silicon and Intel Macs, with
checksums. `install.sh` downloads the right one into `~/.local/bin`, so a new Mac no longer
needs Rust.
