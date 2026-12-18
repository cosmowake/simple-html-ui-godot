#!/bin/sh
# Runs all tests. Needs a built extension (scripts/build.sh). Set GODOT to your Godot binary.
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

# Runs Godot, with a time limit: a script error can leave it running. It can also skip the rest of a
# test without a word, so it counts as a failure.
godot() {
  code=0
  perl -e 'alarm 180; exec @ARGV' "${GODOT:-godot}" --path demo "$@" > "$log" 2>&1 || code=$?
  if [ "$code" != 0 ] || grep -q "SCRIPT ERROR" "$log"; then
    cat "$log"
    echo "FAILED: $* (exit code $code)"
    exit 1
  fi
}

cargo test -q -p simple-html-ui-core
godot --headless --import # finds new script classes
for method in forward_plus gl_compatibility; do
  for test in panel_test api_test input_test forms_test world_test redraw_test; do
    godot --rendering-method "$method" --script "res://tests/$test.gd"
    echo "Godot, $method: $(tail -1 "$log")"
  done
done
for test in hud_scene_test menu_scene_test inventory_scene_test room_scene_test; do
  godot --script "res://tests/$test.gd"
  echo "$test: $(tail -1 "$log")"
done
scripts/export_test.sh
echo "all tests passed"
