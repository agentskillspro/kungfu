#!/usr/bin/env bash
# Install kungfu for the GitHub Action: use a given binary, else the release
# binary for the requested version, else build this action's own source.
set -euo pipefail

if [ -n "${KUNGFU_BIN_INPUT:-}" ]; then
  [ -x "$KUNGFU_BIN_INPUT" ] || { echo "::error::kungfu-bin '$KUNGFU_BIN_INPUT' is not an executable"; exit 1; }
  echo "bin=$KUNGFU_BIN_INPUT" >> "$GITHUB_OUTPUT"
  exit 0
fi

dir="$RUNNER_TEMP/kungfu-bin"
mkdir -p "$dir"
version="${KUNGFU_VERSION:-latest}"

# Release binaries exist for Linux and macOS; install.sh verifies SHA256SUMS.
if [ "$version" != "source" ] && [ "${RUNNER_OS:-}" != "Windows" ] && \
   KUNGFU_VERSION="$version" KUNGFU_BIN_DIR="$dir" sh "$GITHUB_ACTION_PATH/install.sh" >/dev/null 2>&1 && \
   [ -x "$dir/kungfu" ]; then
  echo "Installed $("$dir/kungfu" --version) from the GitHub release"
  echo "bin=$dir/kungfu" >> "$GITHUB_OUTPUT"
  exit 0
fi

echo "::notice title=kungfu::No release binary for '$version' on this runner; building kungfu from source (takes a few minutes)."
command -v cargo >/dev/null || { echo "::error::cargo is needed to build kungfu from source"; exit 1; }
cargo install --locked --quiet --path "$GITHUB_ACTION_PATH" --root "$RUNNER_TEMP/kungfu-src"
bin="$RUNNER_TEMP/kungfu-src/bin/kungfu"
[ -x "$bin" ] || bin="$bin.exe"
echo "Built $("$bin" --version) from source"
echo "bin=$bin" >> "$GITHUB_OUTPUT"
