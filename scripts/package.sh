#!/bin/sh
# Makes dist/hudml-<version>.zip, the thing that people download, from dist/bin (see build_dist.sh) and
# dist/THIRD_PARTY_LICENSES.md (see licenses.sh).
set -eu
cd "$(dirname "$0")/.."
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
zip="dist/hudml-$version.zip"
addon=dist/stage/addons/hudml
rm -rf dist/stage "$zip"
mkdir -p "$addon/docs"
cp demo/addons/hudml/*.gd demo/addons/hudml/*.uid demo/addons/hudml/icon.svg demo/addons/hudml/icon.svg.import "$addon/"
cp -R demo/addons/hudml/web "$addon/web"
cp packaging/hudml.gdextension LICENSE README.md README.ru.md dist/THIRD_PARTY_LICENSES.md "$addon/"
cp docs/guide.md docs/guide.ru.md docs/css.md docs/css.ru.md "$addon/docs/"
cp -R dist/bin "$addon/bin"

# Stores turn down plugins that promise a library and do not have it.
sed -n 's/^.* = "\(bin\/.*\)"/\1/p' packaging/hudml.gdextension | while read -r lib; do
  [ -e "$addon/$lib" ] || { echo "missing: $lib" >&2; exit 1; }
done

(cd dist/stage && zip -qrX "../../$zip" addons)
echo "$zip ($(du -h "$zip" | cut -f1))"
