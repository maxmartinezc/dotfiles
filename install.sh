#!/bin/sh
# Installs the dotfiles binary from the latest GitHub release (or the one in
# DOTFILES_VERSION, such as v0.2.0) into ~/.local/bin (or DOTFILES_BIN_DIR).
#
# The repository is private, so the download uses your GitHub login: the gh CLI
# when it is installed and logged in, else a token in GITHUB_TOKEN with read
# access to the repository's contents.
set -eu

repo="${DOTFILES_GITHUB_REPO:-maxmartinezc/dotfiles}"
bin_dir="${DOTFILES_BIN_DIR:-$HOME/.local/bin}"
version="${DOTFILES_VERSION:-latest}"

say() { printf '%s\n' "$*"; }
fail() { say "install.sh: $*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || fail "dotfiles runs on macOS only"
# One universal binary: it runs on Intel and Apple Silicon Macs.
archive="dotfiles-universal-apple-darwin.tar.gz"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Downloads asset $1 of the release into $work, with gh.
with_gh() {
    if [ "$version" = latest ]; then
        gh release download --repo "$repo" --pattern "$1" --dir "$work"
    else
        gh release download "$version" --repo "$repo" --pattern "$1" --dir "$work"
    fi
}

# Downloads asset $1 of the release into $work, with curl and GITHUB_TOKEN.
with_token() {
    api="https://api.github.com/repos/$repo/releases"
    if [ "$version" = latest ]; then api="$api/latest"; else api="$api/tags/$version"; fi
    [ -f "$work/release.json" ] ||
        curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
            -H "Accept: application/vnd.github+json" "$api" -o "$work/release.json" ||
        fail "could not read the release from $repo (check GITHUB_TOKEN)"
    # The asset's API URL, read with macOS's plutil, which understands JSON.
    url="" i=0
    while name="$(plutil -extract "assets.$i.name" raw -o - "$work/release.json" 2> /dev/null)"; do
        if [ "$name" = "$1" ]; then
            url="$(plutil -extract "assets.$i.url" raw -o - "$work/release.json")"
            break
        fi
        i=$((i + 1))
    done
    [ -n "$url" ] || fail "the release has no $1"
    curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
        -H "Accept: application/octet-stream" "$url" -o "$work/$1"
}

download() {
    if command -v gh > /dev/null 2>&1 && gh auth status > /dev/null 2>&1; then
        with_gh "$1"
    elif [ -n "${GITHUB_TOKEN:-}" ]; then
        with_token "$1"
    else
        fail "log in first: install gh and run 'gh auth login', or set GITHUB_TOKEN"
    fi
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
