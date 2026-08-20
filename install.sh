#!/usr/bin/env bash
set -euo pipefail

# KungFu Installer
# Builds from source and installs the kungfu binary with embedded Web UI.

INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
BUILD_TYPE="${BUILD_TYPE:-release}"
SKIP_WEBUI="${SKIP_WEBUI:-false}"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
BLUE='\033[0;34m'
NC='\033[0m'

info()  { echo -e "${BLUE}[info]${NC}  $*"; }
ok()    { echo -e "${GREEN}[ok]${NC}    $*"; }
warn()  { echo -e "${YELLOW}[warn]${NC}  $*"; }
error() { echo -e "${RED}[error]${NC} $*" >&2; }

# ------------------------------------------------------------------
# Prerequisite checks
# ------------------------------------------------------------------
check_prerequisites() {
    info "Checking prerequisites..."

    if ! command -v cargo &>/dev/null; then
        error "Rust toolchain not found. Install from https://rustup.rs"
        exit 1
    fi
    ok "Rust toolchain found ($(rustc --version))"

    if [ "$SKIP_WEBUI" = "false" ]; then
        if ! command -v node &>/dev/null; then
            error "Node.js not found. Install from https://nodejs.org (v18+)"
            exit 1
        fi
        ok "Node.js found ($(node --version))"

        if ! command -v npm &>/dev/null; then
            error "npm not found."
            exit 1
        fi
        ok "npm found ($(npm --version))"
    fi
}

# ------------------------------------------------------------------
# Build Web UI
# ------------------------------------------------------------------
build_webui() {
    if [ "$SKIP_WEBUI" = "false" ]; then
        info "Building Web UI..."
        pushd web-ui >/dev/null
        npm install --prefer-offline --no-audit --no-fund 2>/dev/null
        npm run build
        popd >/dev/null
        ok "Web UI built successfully"
    else
        warn "Skipping Web UI build (SKIP_WEBUI=true)"
    fi
}

# ------------------------------------------------------------------
# Build binary
# ------------------------------------------------------------------
build_binary() {
    info "Building kungfu binary (${BUILD_TYPE})..."

    # Embed the web UI only when it was actually built. `embedded-ui` reads
    # web-ui/dist at COMPILE time, so enabling it after SKIP_WEBUI=true fails the
    # build outright; leaving it OFF after building the UI is worse in the other
    # direction — npm runs, dist appears, and the binary still answers
    # `web_ui_not_bundled` on /ui with nothing to explain the contradiction.
    FEATURES=()
    if [ "$SKIP_WEBUI" = "false" ] && [ -d web-ui/dist ]; then
        FEATURES=(--features embedded-ui)
        info "Embedding the web UI into the binary"
    else
        warn "Building WITHOUT the web UI; /ui will report web_ui_not_bundled"
    fi

    if [ "$BUILD_TYPE" = "release" ]; then
        cargo build --release "${FEATURES[@]}"
        BINARY_PATH="target/release/kungfu"
    else
        cargo build "${FEATURES[@]}"
        BINARY_PATH="target/debug/kungfu"
    fi

    if [ ! -f "$BINARY_PATH" ]; then
        error "Build failed - binary not found at $BINARY_PATH"
        exit 1
    fi

    ok "Binary built: $BINARY_PATH ($(du -h "$BINARY_PATH" | cut -f1))"
}

# ------------------------------------------------------------------
# Install
# ------------------------------------------------------------------
install_binary() {
    info "Installing to ${INSTALL_DIR}/kungfu..."

    if [ -w "$INSTALL_DIR" ]; then
        cp "$BINARY_PATH" "${INSTALL_DIR}/kungfu"
    else
        warn "Requires sudo to install to $INSTALL_DIR"
        sudo cp "$BINARY_PATH" "${INSTALL_DIR}/kungfu"
        sudo chmod +x "${INSTALL_DIR}/kungfu"
    fi

    ok "Installed: ${INSTALL_DIR}/kungfu"
}

# ------------------------------------------------------------------
# Post-install setup
# ------------------------------------------------------------------
post_install() {
    KUNGFU_HOME="${HOME}/.kungfu"

    if [ ! -d "$KUNGFU_HOME" ]; then
        mkdir -p "${KUNGFU_HOME}/skills"
        info "Created ${KUNGFU_HOME}/skills"
    fi

    if [ ! -f "${KUNGFU_HOME}/config.toml" ]; then
        cat > "${KUNGFU_HOME}/config.toml" <<'EOF'
[server]
host = "127.0.0.1"
port = 8400

[runtime]
timeout_ms = 30000

[skills]
path = "~/.kungfu/skills"

[[registry]]
name = "claudeskillspro"
url = "https://raw.githubusercontent.com/claudeskillspro/kungfu-registry/main"
registry_type = "github"
priority = 100
EOF
        ok "Created default config at ${KUNGFU_HOME}/config.toml"
    fi
}

# ------------------------------------------------------------------
# Verify
# ------------------------------------------------------------------
verify_install() {
    echo ""
    if command -v kungfu &>/dev/null; then
        ok "kungfu is available on PATH"
        info "Version: $(kungfu --version 2>/dev/null || echo 'unknown')"
    else
        warn "kungfu is not on PATH. Add ${INSTALL_DIR} to your PATH:"
        echo "    export PATH=\"${INSTALL_DIR}:\$PATH\""
    fi
    echo ""
    info "Quick start:"
    echo "    kungfu serve --skills-dir ~/.kungfu/skills"
    echo "    # Web UI available at http://localhost:8400/ui"
    echo ""
}

# ------------------------------------------------------------------
# Main
# ------------------------------------------------------------------
main() {
    echo ""
    echo -e "${BLUE}KungFu Installer${NC}"
    echo "────────────────────────────────"
    echo ""

    # Ensure we're in the project root
    if [ ! -f "Cargo.toml" ]; then
        error "Run this script from the project root (where Cargo.toml is)."
        exit 1
    fi

    check_prerequisites
    echo ""
    build_webui
    echo ""
    build_binary
    echo ""
    install_binary
    post_install
    echo ""
    verify_install
}

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --debug)
            BUILD_TYPE="debug"
            shift
            ;;
        --skip-webui)
            SKIP_WEBUI="true"
            shift
            ;;
        --install-dir)
            INSTALL_DIR="$2"
            shift 2
            ;;
        --help|-h)
            echo "Usage: ./install.sh [OPTIONS]"
            echo ""
            echo "Options:"
            echo "  --debug         Build debug binary (faster compile, larger binary)"
            echo "  --skip-webui    Skip building the Web UI (no embedded UI)"
            echo "  --install-dir   Installation directory [default: /usr/local/bin]"
            echo "  -h, --help      Show this help"
            echo ""
            echo "Environment variables:"
            echo "  INSTALL_DIR     Installation directory"
            echo "  BUILD_TYPE      'release' (default) or 'debug'"
            echo "  SKIP_WEBUI      Set to 'true' to skip Web UI build"
            exit 0
            ;;
        *)
            error "Unknown option: $1"
            exit 1
            ;;
    esac
done

main
