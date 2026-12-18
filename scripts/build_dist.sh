#!/bin/sh
# Builds the library that is published for one system, into dist/bin. Usage: scripts/build_dist.sh windows|linux|macos
# Windows and macOS libraries can only be built there; linux needs cargo-zigbuild. PROFILE=release is quicker.
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
profile="${PROFILE:-dist}"
out="dist/bin/$1"
rm -rf "$out"
mkdir -p "$out"

case "$1" in
  windows)
    # Without this, players would have to install Microsoft's Visual C++ runtime.
    RUSTFLAGS="-C target-feature=+crt-static" cargo build --locked -p simple_html_ui --profile "$profile" --target x86_64-pc-windows-msvc
    cp "target/x86_64-pc-windows-msvc/$profile/simple_html_ui.dll" "$out/simple_html_ui.windows.x86_64.dll"
    ;;

  linux)
    # The oldest glibc that Godot itself runs with.
    cargo zigbuild --locked -p simple_html_ui --profile "$profile" --target x86_64-unknown-linux-gnu.2.28
    lib="$out/libsimple_html_ui.linux.x86_64.so"
    cp "target/x86_64-unknown-linux-gnu/$profile/libsimple_html_ui.so" "$lib"
    newest="$(LC_ALL=C readelf -V "$lib" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)"
    echo "needs $newest"
    [ "$(printf '%s\n' "$newest" GLIBC_2.28 | sort -V | tail -1)" = GLIBC_2.28 ] || exit 1
    ;;

  macos)
    export MACOSX_DEPLOYMENT_TARGET=11.0
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
      cargo build --locked -p simple_html_ui --profile "$profile" --target "$target"
    done
    framework="$out/libsimple_html_ui.macos.framework"
    mkdir -p "$framework/Resources"
    lipo -create -output "$framework/libsimple_html_ui.macos" \
      "target/aarch64-apple-darwin/$profile/libsimple_html_ui.dylib" "target/x86_64-apple-darwin/$profile/libsimple_html_ui.dylib"
    install_name_tool -id @rpath/libsimple_html_ui.macos.framework/libsimple_html_ui.macos "$framework/libsimple_html_ui.macos"
    version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
    cat > "$framework/Resources/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundlePackageType</key><string>FMWK</string>
	<key>CFBundleIdentifier</key><string>io.github.cosmowake.simple-html-ui</string>
	<key>CFBundleName</key><string>Simple HTML UI</string>
	<key>CFBundleExecutable</key><string>libsimple_html_ui.macos</string>
	<key>CFBundleShortVersionString</key><string>$version</string>
	<key>CFBundleVersion</key><string>$version</string>
	<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
	<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
</dict>
</plist>
END
    codesign --force --sign - "$framework"
    codesign --verify --strict "$framework"
    ;;

  *) echo "usage: $0 windows|linux|macos" >&2; exit 2 ;;
esac
find "$out" -type f -exec du -h {} +
