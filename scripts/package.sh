#!/usr/bin/env bash
# Build konjyn for one target and drop a ready-to-ship archive into dist/.
#
#   scripts/package.sh                        # host target
#   scripts/package.sh x86_64-apple-darwin    # any installed target
#
# The archive mirrors the GitHub release assets: konjyn-<version>-<target>.tar.gz
# (or .zip on Windows) plus a .sha256 next to it.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

host=$(rustc -vV | awk '/^host:/ {print $2}')
target=${1:-$host}
version=$(awk -F'"' '/^version/ {print $2; exit}' Cargo.toml)

cargo build --release --locked --target "$target"

name="konjyn-$version-$target"
stage="dist/$name"
rm -rf "$stage"
mkdir -p "$stage" dist

case "$target" in
  *windows*) bin="target/$target/release/konjyn.exe"; out="dist/$name.zip" ;;
  *)         bin="target/$target/release/konjyn";     out="dist/$name.tar.gz" ;;
esac

cp "$bin" "$stage/"
cp konjyn.conf README.md LICENSE "$stage/"

if [ "${out##*.}" = "zip" ]; then
  (cd dist && zip -qr "$name.zip" "$name")
else
  (cd dist && tar -czf "$name.tar.gz" "$name")
fi

if command -v sha256sum >/dev/null 2>&1; then
  (cd dist && sha256sum "$(basename "$out")" > "$(basename "$out").sha256")
else
  (cd dist && shasum -a 256 "$(basename "$out")" > "$(basename "$out").sha256")
fi

echo "packaged $out"
