#!/usr/bin/env bash
# Pack the release binaries of one target into dist/dclean-<tag>-<target>.tar.gz and write its
# .sha256 file next to it. Usage: package.sh <tag> <target> <binary dir>
set -euo pipefail
tag="$1" target="$2" bin_dir="$3"
name="dclean-$tag-$target"
stage="$(mktemp -d)/$name"
mkdir -p "$stage" dist
cp "$bin_dir/dclean" "$bin_dir/dclean-gui" "$stage/"
cp README.md LICENSE* CHANGELOG.md "$stage/" 2>/dev/null || true
tar -czf "dist/$name.tar.gz" -C "$(dirname "$stage")" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "dist/$name.tar.gz"
