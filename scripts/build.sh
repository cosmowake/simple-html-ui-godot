#!/bin/sh
# Builds the extension and copies it into the demo project. Usage: scripts/build.sh [debug|release|dist]
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
mode="${1:-debug}"
case "$mode" in
  debug)   cargo build -p hudml ;;
  release) cargo build -p hudml --release ;;
  dist)    cargo build -p hudml --profile dist ;;
  *) echo "usage: $0 [debug|release|dist]" >&2; exit 2 ;;
esac
case "$(uname)" in
  Darwin) lib=libhudml.dylib; out=libhudml.macos.dylib ;;
  Linux)  lib=libhudml.so;    out=libhudml.linux.so ;;
  *)      lib=hudml.dll;      out=hudml.windows.dll ;;
esac
out="demo/addons/hudml/bin/$out"
# Replace rather than overwrite: macOS kills a process whose mapped, signed library changes in place.
rm -f "$out"
cp "target/$mode/$lib" "$out"
echo "built $out ($(du -h "$out" | cut -f1))"
