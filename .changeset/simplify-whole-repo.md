---
default: patch
---
# Faster repair and sync, and a simpler codebase

`repair` no longer asks Homebrew and npm twice, and `sync` reads the repository's
default branch once. A few messages are clearer ("1 problem found", the `brewfiles`
field named in manifest errors, a failed starter commit in `init`). Support for
migrating from the old shell tool (its `com.dotfiles.repo-watch` agent and
`dotfiles.sh` checkouts) is removed.
