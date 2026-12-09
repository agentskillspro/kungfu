#!/bin/sh
# Record tui.webp with VHS in Docker. Needs a Linux kungfu binary that runs on
# the VHS image (glibc 2.28 build: cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28).
#   record-tui.sh <kungfu-binary> <output-dir>...
set -eu
bin=$1; shift
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$bin" "$work/kungfu"
cp -r "$here/../../starter" "$work/skills"
cp -r "$here/demo-skills/." "$work/skills/"
cp "$here/tui.tape" "$work/"
docker run --rm -v "$work:/vhs" -w /vhs ghcr.io/charmbracelet/vhs tui.tape
for out in "$@"; do
    mkdir -p "$out"
    node -e "require('sharp')('$work/tui.png').webp({quality:88}).toFile('$out/tui.webp')" 
done
