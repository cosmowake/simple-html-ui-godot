#!/bin/sh
# Builds the extension and copies it into the demo project. Usage: scripts/build.sh [debug|release|dist]
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
mode="${1:-debug}"
case "$mode" in
  debug)   cargo build -p simple_html_ui ;;
  release) cargo build -p simple_html_ui --release ;;
  dist)    cargo build -p simple_html_ui --profile dist ;;
  *) echo "usage: $0 [debug|release|dist]" >&2; exit 2 ;;
esac
case "$(uname)" in
  Darwin) lib=libsimple_html_ui.dylib; out=libsimple_html_ui.macos.dylib ;;
  Linux)  lib=libsimple_html_ui.so;    out=libsimple_html_ui.linux.so ;;
  *)      lib=simple_html_ui.dll;      out=simple_html_ui.windows.dll ;;
esac
out="demo/addons/simple_html_ui/bin/$out"
# Replace rather than overwrite: macOS kills a process whose mapped, signed library changes in place.
rm -f "$out"
cp "target/$mode/$lib" "$out"
echo "built $out ($(du -h "$out" | cut -f1))"
