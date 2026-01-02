# Installation

This guide covers installing the OpenSkills runtime on your system.

## Quick Install

=== "Linux/macOS"

    ```bash
    # Download and install
    curl -sSL https://openskills.dev/install.sh | bash

    # Verify installation
    openskills --version
    ```

=== "Windows"

    ```powershell
    # Download from GitHub releases
    Invoke-WebRequest -Uri "https://github.com/openskills/openskills/releases/latest/download/openskills-windows-x64.zip" -OutFile openskills.zip
    Expand-Archive openskills.zip -DestinationPath $env:LOCALAPPDATA\openskills

    # Add to PATH
    $env:PATH += ";$env:LOCALAPPDATA\openskills"
    ```

## Build from Source

If you prefer to build from source or need the latest development version:

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (1.70 or later)
- Git

### Steps

```bash
# Clone the repository
git clone https://github.com/openskills/openskills
cd openskills/openskills-runtime

# Build release binary
cargo build --release

# The binary is at ./target/release/openskills
./target/release/openskills --version
```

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
openskills doctor
```

Expected output:

```
OpenSkills Runtime v0.1.0
─────────────────────────
✓ Runtime binary found
✓ Skills directory configured
✓ Python 3.x available (for script skills)
✓ Configuration valid

All checks passed!
```

## Configuration

The runtime looks for configuration in these locations (in order):

1. `./openskills.toml` (current directory)
2. `~/.openskills/config.toml` (user home)
3. `/etc/openskills/config.toml` (system-wide)

### Basic Configuration

Create `~/.openskills/config.toml`:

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
path = "~/.openskills/skills"

[[registry]]
name = "openskills-public"
url = "https://raw.githubusercontent.com/openskills/openskills-registry/main"
priority = 100
```

## Directory Structure

After installation, the default structure is:

```
~/.openskills/
├── config.toml          # Runtime configuration
├── skills/              # Installed skills
│   ├── hello-world/
│   │   └── SKILL.md
│   └── pdf-processor/
│       ├── SKILL.md
│       └── skill.wasm
├── cache/               # Registry cache
│   └── index.db
└── logs/                # Audit logs (optional)
    └── audit.log
```

## Next Steps

Now that you have OpenSkills installed, proceed to the [Quick Start](quickstart.md) guide to run your first skill.
