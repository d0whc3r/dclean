#!/usr/bin/env bash
# Pack the CLI binary of one target into dist/dclean-<tag>-<target>.tar.gz, or .zip with
# dclean.exe for Windows, and write its .sha256 file next to it.
# Usage: package.sh <tag> <target> <binary dir>
set -euo pipefail
tag="$1" target="$2" bin_dir="$3"
name="dclean-$tag-$target"
stage="$(mktemp -d)/$name"
mkdir -p "$stage" dist
cp README.md LICENSE* CHANGELOG.md "$stage/" 2>/dev/null || true
case "$target" in
  *-windows-*)
    cp "$bin_dir/dclean.exe" "$stage/"
    archive="$name.zip"
    # The zipfile module of Python needs no zip tool on the runner.
    (cd "$(dirname "$stage")" && python3 -m zipfile -c "$OLDPWD/dist/$archive" "$name")
    ;;
  *)
    cp "$bin_dir/dclean" "$stage/"
    archive="$name.tar.gz"
    tar -czf "dist/$archive" -C "$(dirname "$stage")" "$name"
    ;;
esac
(cd dist && sha256sum "$archive" > "$archive.sha256")
echo "dist/$archive"
