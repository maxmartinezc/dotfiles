---
default: minor
---

# `repair` replaces `install`, `update` is gone, and `status --links`

`dotfiles install` is now `dotfiles repair`, so it is not confused with installing the
`dotfiles` binary: it makes this Mac match the repository (links, every setup step, the
watcher), and `status` points to it when something is not set up. `dotfiles update` is
gone, because `sync` already brings in and sets up what is new; with it goes `--deps`.
`dotfiles status --links` also lists every linked file.
