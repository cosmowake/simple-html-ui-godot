#!/bin/sh
# Runs all tests. Needs a built extension (scripts/build.sh). Set GODOT to your Godot binary.
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
cargo test -q -p hudml-core
for method in forward_plus gl_compatibility; do
  echo "Godot, $method:"
  # A script error leaves Godot running, so give it a time limit.
  perl -e 'alarm 90; exec @ARGV' "${GODOT:-godot}" --path demo --rendering-method "$method" --script res://tests/panel_test.gd
  perl -e 'alarm 120; exec @ARGV' "${GODOT:-godot}" --path demo --rendering-method "$method" --script res://tests/redraw_test.gd
done
perl -e 'alarm 60; exec @ARGV' "${GODOT:-godot}" --path demo --script res://tests/hud_scene_test.gd
