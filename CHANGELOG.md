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
