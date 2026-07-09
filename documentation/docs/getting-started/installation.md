# Installation

This guide covers installing the KungFu runtime on your system.

## Quick Install

=== "Linux/macOS"

    ```bash
    # Clone and install
    git clone https://github.com/claudeskillspro/kungfu
    cd kungfu
    ./install.sh

    # Verify installation
    kungfu --version
    ```

    The install script:

    1. Checks prerequisites (Rust toolchain, Node.js)
    2. Builds the Vue.js Web UI
    3. Builds the release binary (with embedded UI)
    4. Installs to `/usr/local/bin/kungfu`
    5. Creates `~/.kungfu/` with a default config

    **Options:**

    ```bash
    ./install.sh --help              # Show all options
    ./install.sh --debug             # Debug build (faster compile)
    ./install.sh --skip-webui        # Skip Web UI (no embedded UI)
    ./install.sh --install-dir ~/bin # Custom install location
    ```

=== "Windows"

    ```powershell
    # Clone repository
    git clone https://github.com/claudeskillspro/kungfu
    cd kungfu

    # Build Web UI
    cd web-ui
    npm install
    npm run build
    cd ..

    # Build binary
    cargo build --release

    # Copy to a directory on PATH
    Copy-Item target\release\kungfu.exe $env:LOCALAPPDATA\kungfu\kungfu.exe
    ```

## Build from Source

For manual builds or development:

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (1.70 or later)
- [Node.js](https://nodejs.org/) (v18 or later) -- for the Web UI
- Git

### Steps

```bash
# Clone the repository
git clone https://github.com/claudeskillspro/kungfu
cd kungfu

# Build the Web UI (embedded into the binary)
cd web-ui
npm install
npm run build
cd ..

# Build release binary
cargo build --release

# The binary is at ./target/release/kungfu
./target/release/kungfu --version
```

!!! tip "Skipping the Web UI"
    If you don't need the Web UI, you can skip the `web-ui` build step.
    The binary will still work for CLI and API usage, but `/ui` won't serve
    any content.

### Cross-Compilation

Build for other platforms:

```bash
# Add target
rustup target add aarch64-unknown-linux-gnu

# Build for ARM64 Linux
cargo build --release --target aarch64-unknown-linux-gnu
```

## Verify Installation

Run the doctor command to check your installation:

```bash
kungfu doctor
```

Expected output:

```
KungFu Runtime v0.1.0
─────────────────────────
✓ Runtime binary found
✓ Skills directory configured
✓ Python 3.x available (for script skills)
✓ Configuration valid

All checks passed!
```

## Configuration

The runtime looks for configuration in these locations (in order):

1. `./kungfu.toml` (current directory)
2. `~/.kungfu/config.toml` (user home)
3. `/etc/kungfu/config.toml` (system-wide)

### Basic Configuration

Create `~/.kungfu/config.toml`:

```toml
[server]
host = "127.0.0.1"
port = 8400

[runtime]
max_memory_mb = 128
max_fuel = 10000000
timeout_ms = 30000

[skills]
# Local skills directory
path = "~/.kungfu/skills"

[[registry]]
name = "kungfu-public"
url = "https://raw.githubusercontent.com/kungfu/kungfu-registry/main"
priority = 100
```

## Directory Structure

After installation, the default structure is:

```
~/.kungfu/
├── config.toml          # Runtime configuration
├── skills/              # Installed skills
│   ├── hello-world/
│   │   └── SKILL.md
│   └── pdf-processor/
│       ├── SKILL.md
│       └── skill.wasm
├── scans.db             # Security scan history (SQLite)
├── cache/               # Registry cache
│   └── index.db
└── logs/                # Audit logs (optional)
    └── audit.log
```

## Next Steps

Now that you have KungFu installed, proceed to the [Quick Start](quickstart.md) guide to run your first skill.
