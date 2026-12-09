#!/bin/sh
# Install kungfu — a self-hosted server and scanner for Agent Skills.
#
#   curl -fsSL https://raw.githubusercontent.com/claudeskillspro/kungfu/main/install.sh | sh
#
# Downloads the release binary for this machine, verifies it against the
# release's SHA256SUMS, and installs it to ~/.local/bin (no sudo needed).
#
# Options (flags or environment variables):
#   --version X.Y.Z    KUNGFU_VERSION     install a specific release (default: latest)
#   --bin-dir DIR      KUNGFU_BIN_DIR     install directory (default: ~/.local/bin)
#                      KUNGFU_BASE_URL    download from a mirror instead of GitHub
#                                         (a directory holding the release files)
set -eu

REPO="claudeskillspro/kungfu"
VERSION="${KUNGFU_VERSION:-latest}"
BIN_DIR="${KUNGFU_BIN_DIR:-$HOME/.local/bin}"
BASE_URL="${KUNGFU_BASE_URL:-}"

say() { printf '%s\n' "$*"; }
fail() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
        --bin-dir) BIN_DIR="${2:?--bin-dir needs a value}"; shift 2 ;;
        -h|--help) sed -n '2,14p' "$0" 2>/dev/null || true; exit 0 ;;
        *) fail "unknown option: $1" ;;
    esac
done

detect_target() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$arch" in
        x86_64|amd64) arch=x86_64 ;;
        arm64|aarch64) arch=aarch64 ;;
        *) return 1 ;;
    esac
    case "$os" in
        Linux) echo "${arch}-unknown-linux-gnu" ;;
        Darwin) echo "${arch}-apple-darwin" ;;
        *) return 1 ;;
    esac
}

download() { # url dest
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$1"
    else
        fail "need curl or wget"
    fi
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        fail "need sha256sum or shasum to verify the download"
    fi
}

fallback_to_cargo() {
    say "No prebuilt kungfu binary for this platform ($(uname -s) $(uname -m))."
    if command -v cargo >/dev/null 2>&1; then
        say "Building from source with cargo instead..."
        if [ "$VERSION" = "latest" ]; then
            exec cargo install --locked kungfu-skills
        else
            exec cargo install --locked kungfu-skills --version "${VERSION#v}"
        fi
    fi
    fail "install Rust (https://rustup.rs) and run: cargo install kungfu-skills"
}

TARGET=$(detect_target) || fallback_to_cargo
ARCHIVE="kungfu-${TARGET}.tar.gz"

if [ -z "$BASE_URL" ]; then
    if [ "$VERSION" = "latest" ]; then
        BASE_URL="https://github.com/${REPO}/releases/latest/download"
    else
        BASE_URL="https://github.com/${REPO}/releases/download/v${VERSION#v}"
    fi
fi

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT INT TERM

say "Downloading kungfu ($VERSION) for $TARGET..."
download "$BASE_URL/$ARCHIVE" "$TMP/$ARCHIVE" || fail "download failed: $BASE_URL/$ARCHIVE"
download "$BASE_URL/SHA256SUMS" "$TMP/SHA256SUMS" || fail "download failed: $BASE_URL/SHA256SUMS"

expected=$(grep " $ARCHIVE\$" "$TMP/SHA256SUMS" | cut -d ' ' -f 1)
[ -n "$expected" ] || fail "$ARCHIVE is not listed in SHA256SUMS"
actual=$(sha256_of "$TMP/$ARCHIVE")
[ "$expected" = "$actual" ] || fail "checksum mismatch for $ARCHIVE (expected $expected, got $actual)"

tar -xzf "$TMP/$ARCHIVE" -C "$TMP"
mkdir -p "$BIN_DIR"
install -m 0755 "$TMP/kungfu-${TARGET}/kungfu" "$BIN_DIR/kungfu"

say ""
say "Installed $("$BIN_DIR/kungfu" --version) to $BIN_DIR/kungfu"
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) say ""
       say "$BIN_DIR is not on your PATH. Add it, e.g.:"
       say "  echo 'export PATH=\"$BIN_DIR:\$PATH\"' >> ~/.profile && . ~/.profile" ;;
esac
say ""
say "Next:"
say "  kungfu serve                      # starts with example skills"
say "  open http://127.0.0.1:8400/ui     # browse, run and scan them"
say "  kungfu scan ./some-skill          # check a skill before you trust it"
