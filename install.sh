#!/usr/bin/env sh
# Install the dclean CLI from a GitHub release into ~/.local/bin (or $DCLEAN_BIN_DIR).
# Usage: curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh
#        curl -fsSL .../install.sh | sh -s -- vX.Y.Z   (default: the latest release)
#        curl -fsSL .../install.sh | sh -s -- --uninstall   (removes only the dclean binary)
# DCLEAN_RELEASE_BASE replaces the download URL of the releases, for example with a file:// URL in a test.
# Everything runs inside main, so a download cut in the middle runs nothing.
set -eu

repo="d0whc3r/dclean"
bin_dir="${DCLEAN_BIN_DIR:-$HOME/.local/bin}"
bin_dir="${bin_dir%/}"

fail() {
  echo "dclean install: $*" >&2
  exit 1
}

need() {
  command -v "$1" >/dev/null 2>&1 || fail "this script needs $1."
}

uninstall() {
  bin="$bin_dir/dclean"
  [ -f "$bin" ] || fail "there is no dclean in $bin. Nothing was removed."
  case "$("$bin" --version 2>/dev/null || true)" in
    "dclean "*) ;;
    *) fail "$bin is not dclean. Nothing was removed." ;;
  esac
  config="$("$bin" config path 2>/dev/null)" || config=""
  rm -f "$bin"
  echo "Removed $bin"
  echo "Kept the config folder ${config:-${XDG_CONFIG_HOME:-$HOME/.config}/dclean}, with the history."
}

main() {
  if [ "${1:-}" = "--uninstall" ]; then
    uninstall
    return
  fi
  need curl
  need tar

  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target=x86_64-unknown-linux-musl ;;
    Darwin-arm64) target=aarch64-apple-darwin ;;
    Darwin-x86_64) target=x86_64-apple-darwin ;;
    *) fail "there is no dclean build for $(uname -s) $(uname -m)." ;;
  esac

  if [ $# -gt 0 ]; then
    tag="$1"
  else
    # GitHub redirects /releases/latest to /releases/tag/<tag>.
    latest="$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest")" ||
      fail "cannot find the latest release of $repo."
    tag="${latest##*/}"
    case "$tag" in
      v*) ;;
      *) fail "$repo has no release yet." ;;
    esac
  fi

  name="dclean-$tag-$target"
  url="${DCLEAN_RELEASE_BASE:-https://github.com/$repo/releases/download}/$tag/$name.tar.gz"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT

  echo "Downloading dclean $tag for $target"
  curl -fsSL -o "$tmp/$name.tar.gz" "$url" || fail "cannot download $url."
  curl -fsSL -o "$tmp/$name.tar.gz.sha256" "$url.sha256" || fail "cannot download $url.sha256."

  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmp" && sha256sum -c "$name.tar.gz.sha256" >/dev/null) || fail "the SHA-256 sum of $name.tar.gz does not match."
  else
    need shasum
    (cd "$tmp" && shasum -a 256 -c "$name.tar.gz.sha256" >/dev/null) || fail "the SHA-256 sum of $name.tar.gz does not match."
  fi

  tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
  mkdir -p "$bin_dir"
  install -m 755 "$tmp/$name/dclean" "$bin_dir/"
  echo "Installed dclean $tag in $bin_dir"

  case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "Add $bin_dir to your PATH, for example: export PATH=\"$bin_dir:\$PATH\"" ;;
  esac

  found="$(command -v dclean 2>/dev/null)" || found=""
  if [ -n "$found" ] && [ "$found" != "$bin_dir/dclean" ]; then
    echo "Warning: the dclean command runs $found, not $bin_dir/dclean. Remove $found, or put $bin_dir before its folder in your PATH." >&2
  fi
}

main "$@"
