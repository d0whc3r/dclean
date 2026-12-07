#!/usr/bin/env sh
# Install dclean and dclean-gui from a GitHub release into ~/.local/bin (or $DCLEAN_BIN_DIR).
# The repository is private, so the download uses the GitHub CLI and its login.
# Usage: sh install.sh [vX.Y.Z]   (default: the latest release)
set -eu
repo="d0whc3r/disk-cleanup"
bin_dir="${DCLEAN_BIN_DIR:-$HOME/.local/bin}"
tag="${1:-$(gh release view --repo "$repo" --json tagName --jq .tagName)}"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-gnu ;;
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  *) echo "No dclean build for $(uname -s) $(uname -m)." >&2; exit 1 ;;
esac

name="dclean-$tag-$target"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
gh release download "$tag" --repo "$repo" --dir "$tmp" --pattern "$name.tar.gz" --pattern "$name.tar.gz.sha256"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$tmp" && sha256sum -c "$name.tar.gz.sha256")
else
  (cd "$tmp" && shasum -a 256 -c "$name.tar.gz.sha256")
fi
tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$bin_dir"
install -m 755 "$tmp/$name/dclean" "$tmp/$name/dclean-gui" "$bin_dir/"
echo "Installed dclean $tag in $bin_dir"
