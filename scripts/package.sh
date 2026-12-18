#!/bin/sh
# Makes dist/simple-html-ui-<version>.zip, the thing that people download, from dist/bin (see build_dist.sh) and
# dist/THIRD_PARTY_LICENSES.md (see licenses.sh).
set -eu
cd "$(dirname "$0")/.."
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
zip="dist/simple-html-ui-$version.zip"
addon=dist/stage/addons/simple_html_ui
rm -rf dist/stage "$zip"
mkdir -p "$addon/docs"
cp demo/addons/simple_html_ui/*.gd demo/addons/simple_html_ui/*.uid demo/addons/simple_html_ui/icon.svg demo/addons/simple_html_ui/icon.svg.import "$addon/"
cp -R demo/addons/simple_html_ui/web "$addon/web"
cp packaging/simple_html_ui.gdextension LICENSE README.md README.ru.md dist/THIRD_PARTY_LICENSES.md "$addon/"
cp docs/guide.md docs/guide.ru.md docs/css.md docs/css.ru.md "$addon/docs/"
cp -R dist/bin "$addon/bin"

# Stores turn down plugins that promise a library and do not have it.
sed -n 's/^.* = "\(bin\/.*\)"/\1/p' packaging/simple_html_ui.gdextension | while read -r lib; do
  [ -e "$addon/$lib" ] || { echo "missing: $lib" >&2; exit 1; }
done

(cd dist/stage && zip -qrX "../../$zip" addons)
echo "$zip ($(du -h "$zip" | cut -f1))"
