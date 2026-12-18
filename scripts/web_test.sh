#!/bin/sh
# Exports a small game for the web and tests it in Chrome. Needs a built extension, Godot's export templates
# and Node. Set GODOT to your Godot binary.
set -eu
cd "$(dirname "$0")/.."
godot="${GODOT:-godot}"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT

# $1: a folder in tests/
export_game() {
  cp -R "tests/$1" "$dir/$1"
  mkdir -p "$dir/$1/addons" "$dir/$1-out"
  cp -R demo/addons/simple_html_ui "$dir/$1/addons/"
  cat > "$dir/$1/export_presets.cfg" <<END
[preset.0]

name="web"
platform="Web"
runnable=true
export_filter="all_resources"
include_filter=""
exclude_filter="drafts/*"
export_path=""

[preset.0.options]

variant/extensions_support=false
variant/thread_support=false
vram_texture_compression/for_desktop=true
END
  "$godot" --headless --path "$dir/$1" --import > "$dir/log" 2>&1 || { cat "$dir/log"; exit 1; }
  "$godot" --headless --path "$dir/$1" --export-debug web "$dir/$1-out/index.html" > "$dir/log" 2>&1 || { cat "$dir/log"; exit 1; }
}

export_game web
node scripts/web/test.mjs "$dir/web-out" "$@"
export_game export
node scripts/web/run.mjs "$dir/export-out"
