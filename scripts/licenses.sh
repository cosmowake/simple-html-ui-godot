#!/bin/sh
# Collects the licenses of everything that the library is made of. Needs cargo-about.
set -eu
cd "$(dirname "$0")/.."
PATH="$HOME/.cargo/bin:$PATH"
mkdir -p dist
out=dist/THIRD_PARTY_LICENSES.md
cargo about generate --locked --fail -m crates/gdext/Cargo.toml -c packaging/about.toml packaging/about.hbs -o "$out"
{
  printf '\n## Noto Sans\n\nThe font that pages use if they do not name one.\n\n```\n'
  cat crates/gdext/fonts/OFL.txt
  printf '```\n'
} >> "$out"
echo "$out ($(wc -l < "$out") lines)"
