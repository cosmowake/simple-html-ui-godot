#!/bin/sh
# Builds the extension and copies it into the demo project. Usage: scripts/build.sh [debug|release]
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
mode="${1:-debug}"
case "$mode" in
  debug)   cargo build -p hudml ;;
  release) cargo build -p hudml --release ;;
  *) echo "usage: $0 [debug|release]" >&2; exit 2 ;;
esac
# Replace rather than overwrite: macOS kills a process whose mapped, signed library changes in place.
out=demo/addons/hudml/bin/libhudml.macos.dylib
rm -f "$out"
cp "target/$mode/libhudml.dylib" "$out"
echo "built $out ($(du -h "$out" | cut -f1))"
