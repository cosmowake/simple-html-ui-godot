#!/bin/sh
# Exports a small game and runs it, to see that its pages come along. Needs a built extension and Godot's
# export templates. Set GODOT to your Godot binary.
set -eu
cd "$(dirname "$0")/.."
godot="${GODOT:-godot}"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
cp -R tests/export "$dir/game"
mkdir -p "$dir/game/addons" "$dir/out"
cp -R demo/addons/simple_html_ui "$dir/game/addons/"

case "$(uname)" in
  Darwin) platform=macOS; arch=universal; game="$dir/out/game.app"; run="$game/Contents/MacOS/Simple HTML UI export test" ;;
  *)      platform=Linux; arch="$(uname -m | sed s/aarch64/arm64/)"; game="$dir/out/game"; run="$game" ;;
esac

# $1: Export Mode, as in Godot.
export_game() {
  cat > "$dir/game/export_presets.cfg" <<END
[preset.0]

name="test"
platform="$platform"
runnable=true
export_filter="$1"
export_files=PackedStringArray("res://main.tscn")
include_filter=""
exclude_filter="drafts/*"
export_path=""

[preset.0.options]

binary_format/architecture="$arch"
application/bundle_identifier="com.example.simple-html-ui"
codesign/codesign=1
texture_format/s3tc_bptc=true
texture_format/etc2_astc=true
END
  rm -rf "$dir/out"; mkdir "$dir/out"
  "$godot" --headless --path "$dir/game" --export-release test "$game" > "$dir/log" 2>&1 || fail
}

fail() {
  cat "$dir/log"
  echo "FAILED"
  exit 1
}

"$godot" --headless --path "$dir/game" --import > "$dir/log" 2>&1 || fail
export_game scenes
grep -q "Simple HTML UI: the game will not work" "$dir/log" || fail
export_game all_resources
perl -e 'alarm 60; exec @ARGV' "$run" --headless > "$dir/log" 2>&1 || fail
! grep -q "cannot load" "$dir/log" || fail
tail -1 "$dir/log"
