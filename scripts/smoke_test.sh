#!/bin/sh
# Installs a zip made by package.sh into a new project, and opens a page there. Needs no graphics card.
# Usage: GODOT=<path> scripts/smoke_test.sh dist/simple-html-ui-0.1.0.zip
set -eu
zip="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(dirname "$0")/.."
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
cp -R tests/export/. "$dir"
# GitHub's Windows has no unzip.
(cd "$dir" && if command -v unzip > /dev/null; then unzip -q "$zip"; else 7z x "$zip" > /dev/null; fi)
"${GODOT:-godot}" --headless --path "$dir" --import > "$dir/log" 2>&1 || { cat "$dir/log"; exit 1; }
"${GODOT:-godot}" --headless --path "$dir" > "$dir/log" 2>&1 || true
grep -q "GAME: OK" "$dir/log" || { cat "$dir/log"; exit 1; }
! grep -E "^(SCRIPT )?ERROR" "$dir/log" || exit 1
grep "Godot Engine\|GAME: OK" "$dir/log"
