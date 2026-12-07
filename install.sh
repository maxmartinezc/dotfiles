#!/bin/sh
# Installs the dotfiles binary from the latest GitHub release (or the one in
# DOTFILES_VERSION, such as v0.2.0) into ~/.local/bin (or DOTFILES_BIN_DIR).
#
#   curl -fsSL https://raw.githubusercontent.com/maxmartinezc/dotfiles/master/install.sh | sh
set -eu

repo="${DOTFILES_GITHUB_REPO:-maxmartinezc/dotfiles}"
bin_dir="${DOTFILES_BIN_DIR:-$HOME/.local/bin}"
version="${DOTFILES_VERSION:-latest}"

say() { printf '%s\n' "$*"; }
fail() { say "install.sh: $*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || fail "dotfiles runs on macOS only"
# One universal binary: it runs on Intel and Apple Silicon Macs.
archive="dotfiles-universal-apple-darwin.tar.gz"

# GitHub's fixed links to a release's files.
if [ "$version" = latest ]; then
    base="https://github.com/$repo/releases/latest/download"
else
    base="https://github.com/$repo/releases/download/$version"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Downloads file $1 of the release into $work.
download() {
    curl -fsSL "$base/$1" -o "$work/$1" || fail "could not download $1 ($version) from $repo"
}

say "Downloading $archive ($version) from $repo"
download "$archive"
download "$archive.sha256"
(cd "$work" && shasum -a 256 -c "$archive.sha256" > /dev/null) ||
    fail "checksum mismatch for $archive"

tar -xzf "$work/$archive" -C "$work"
mkdir -p "$bin_dir"
install -m 755 "$work/dotfiles" "$bin_dir/dotfiles"
say "Installed $("$bin_dir/dotfiles" version) into $bin_dir"
case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) say "Add $bin_dir to your PATH, for example in ~/.zshrc: export PATH=\"$bin_dir:\$PATH\"" ;;
esac
