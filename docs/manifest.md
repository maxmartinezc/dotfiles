# The manifest: `dotfiles.toml`

A dotfiles repository has a `dotfiles.toml` at its root. It says what to link into the
home folder, which commands to expect, which setup steps to run, how to audit the
repository, and what a person still has to do by hand. Unknown keys are errors, so a
typo never passes silently. `dotfiles check` validates it.

Paths are relative and may not contain `..`, `.`, or empty parts. Repository paths are
relative to the repository root; link targets are relative to the home folder. Where a
field accepts a `~/` path, it means a path under the home folder.

## `[[link]]`: what to link

```toml
[[link]]
source = "shell/zshrc"   # file or folder in the repository
target = ".zshrc"        # path under $HOME; each target may appear once
```

`repair` makes `~/<target>` a symbolic link to `<repo>/<source>`. Anything else at the
target is moved to `~/.dotfiles-backup/<time>-<pid>/` first. A link that already points
into a dotfiles checkout (any folder holding `dotfiles.toml`, or the older `dotfiles.sh`
plus `links.txt`) is repointed without a backup. Links later removed from the manifest are
left in place; delete them by hand. `dotfiles link PATH` writes these entries for you, and `dotfiles unlink PATH` removes one
(moving the file back), keeping the rest of the file and its comments as they are. A
repository without a `dotfiles.toml` gets a starter one, with no links, from `dotfiles init`.

## `[[tool]]`: commands expected on PATH

```toml
[[tool]]
command = "herdr"
required = true          # default false
hint = "install Herdr first"
```

A missing required tool stops a real `init` or `repair`. A missing optional one is reported. Both
appear in `status`.

## `[[step]]`: setup steps, run after linking

Steps run in order on the real home only (an alternate `--home` skips them). Each runs even
if an unrelated step failed. Common keys:

| key        | meaning                                                                    |
|------------|----------------------------------------------------------------------------|
| `name`     | unique, shown in output and `status`                                       |
| `kind`     | `brew-bundle`, `script`, or `npm-global`                                   |
| `needs`    | earlier steps; if one failed, this step is skipped                         |
| `requires` | extra commands that must be on PATH before a real repair starts            |
| `watch`    | repository paths; after `sync` brings changes in, it runs only if these changed |

`dotfiles init` and `dotfiles repair` always run every step; `dotfiles sync` runs a step only
when the changes it brought in touched a path it watches (`repair` runs them all). A step
with an empty `watch` runs on `init` and `repair` only.

### `kind = "brew-bundle"`

```toml
[[step]]
name = "Homebrew packages"
kind = "brew-bundle"
file = "Brewfile"        # default watch: [file]
```

Runs `brew bundle --file <file> --no-upgrade` unless `brew bundle check` is already
satisfied. It never upgrades. `status` reports whether the file is satisfied. Later steps
get `DOTFILES_BREW_DONE=1` so their own scripts can skip a second bundle run.

### `kind = "script"`

```toml
[[step]]
name = "Neovim setup"
kind = "script"
run = "config/nvim/finish-setup.sh"   # or "~/.config/x/setup.sh" to run it through a live path
needs = ["Homebrew packages"]
watch = ["config/nvim"]               # default: [run] for repository scripts, none for ~/ paths
```

Runs `sh <run>` in the repository folder with `DOTFILES_REPO` and `DOTFILES_HOME` set.

### `kind = "npm-global"`

```toml
[[step]]
name = "SRT"
kind = "npm-global"
package = "@anthropic-ai/sandbox-runtime"
version_file = "agent-sandbox/srt/version.txt"   # holds a plain version such as 0.0.49; default watch
command = "srt"                                  # optional: verified on PATH afterwards
```

Installs `package@<pinned version>` with `npm install --global` when another version (or
none) is installed. `status` compares the installed version with the pin.

## `[check]`: the repository audit

`dotfiles check` (and the watcher) always looks for: an invalid manifest or a missing link
source, sensitive file names (`.env`, `.npmrc`, `id_rsa`, `*.pem`, files under `.ssh/`, ...),
and token-like strings (reported by location, never printed); each of these fails the
check. It also notes `/Users/<name>` paths: a note is shown but the check still passes,
since your Macs share the same user name and so the same home path. It scans tracked
files and new files that `.gitignore` does not exclude. `dotfiles link` refuses a file for
the same secrets, never for a home path.

```toml
[check]
require_readmes = true                 # every folder with files needs a README.md
covered = ["config", "shell"]          # every file in these folders must be under a link source
brewfiles = ["Brewfile.personal"]      # also validate these (brew-bundle files always are)

[[check.allow]]                        # a reviewed file whose /Users path needs no note
path = "claude/settings.json"
reason = "the tool writes an absolute path"

[[check.limit]]                        # a text that may appear at most `max` times per file
files = ["claude/settings.json"]
pattern = "herdr-agent-state"
max = 1
message = "keep one hook"
```

Never allowlist a secret: remove it instead. Limits are also printed as warnings by
`repair`.

## `[[todo]]`: things only a person can do

Shown under "To do by hand" in `status` on the real home when every condition holds.

```toml
[[todo]]
text = "run: herdr integration install claude"
if_command = "herdr"                                   # only when this command exists
unless_exists = "~/.claude/hooks/herdr-agent-state.sh" # only while this path is missing
if_linked_now = "Library/.../herdr-profile.json"       # only right after this target was linked
```

## `[watcher]`

```toml
[watcher]
default = "1h"   # 30m, 1h, 3h, 5h, or 8h; used until you choose with `dotfiles watch`
```
