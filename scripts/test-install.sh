#!/usr/bin/env sh
# Test install.sh offline: it installs from a fake release in a temp folder, with a file:// URL.
# Usage: sh scripts/test-install.sh (or make test-install). Prints "ok <case>" or "FAIL <case>" for each case.
set -u

root="$(cd "$(dirname "$0")/.." && pwd)"
installer="$root/install.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
status=0

check() {
  if [ "$1" = 0 ]; then
    echo "ok $2"
  else
    echo "FAIL $2"
    status=1
  fi
}

# The fake release has an archive for each target that install.sh knows.
tag=v9.9.9
release="$tmp/release/$tag"
mkdir -p "$release"
for target in x86_64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin; do
  name="dclean-$tag-$target"
  mkdir -p "$tmp/build/$name"
  cat >"$tmp/build/$name/dclean" <<'EOF'
#!/bin/sh
case "$1" in
  --version) echo "dclean 9.9.9" ;;
  config) echo "$HOME/fake-config" ;;
esac
EOF
  chmod 755 "$tmp/build/$name/dclean"
  tar -czf "$release/$name.tar.gz" -C "$tmp/build" "$name"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$release" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
  else
    (cd "$release" && shasum -a 256 "$name.tar.gz" >"$name.tar.gz.sha256")
  fi
done

export HOME="$tmp/home"
export DCLEAN_RELEASE_BASE="file://$tmp/release"
mkdir -p "$HOME"

# Run install.sh with $1 as DCLEAN_BIN_DIR and the other arguments after `sh -s --`.
# Stdout goes to $tmp/out and stderr to $tmp/err. Returns the exit code of install.sh.
run() {
  dir="$1"
  shift
  DCLEAN_BIN_DIR="$dir" sh -s -- "$@" <"$installer" >"$tmp/out" 2>"$tmp/err"
}

# Case 1: install, then uninstall. Only the dclean binary goes.
bin="$tmp/bin1"
result=1
if run "$bin" "$tag" && [ -x "$bin/dclean" ]; then
  echo keep >"$bin/other"
  if run "$bin" --uninstall && [ ! -e "$bin/dclean" ] && [ -f "$bin/other" ] &&
    grep -qF "$bin/dclean" "$tmp/out" && grep -qF "$HOME/fake-config" "$tmp/out"; then
    result=0
  fi
fi
check "$result" "uninstall removes only the dclean binary"

# Case 2: files that are not dclean, and a missing file. All fail, and nothing is removed.
bin="$tmp/bin2"
binx="$tmp/bin2x"
mkdir -p "$bin" "$binx" "$tmp/bin3"
printf '#!/bin/sh\necho "other 1.0"\n' >"$bin/dclean"
printf '#!/bin/sh\necho "dcleanx 1.0"\n' >"$binx/dclean"
chmod 755 "$bin/dclean" "$binx/dclean"
result=1
if ! run "$bin" --uninstall && [ -f "$bin/dclean" ] && [ -s "$tmp/err" ] &&
  ! run "$binx" --uninstall && [ -f "$binx/dclean" ] && [ -s "$tmp/err" ] &&
  ! run "$tmp/bin3" --uninstall && grep -qF "there is no dclean in $tmp/bin3/dclean" "$tmp/err"; then
  result=0
fi
check "$result" "uninstall refuses a foreign file"

# Case 3: the installed dclean comes first on PATH. DCLEAN_BIN_DIR ends with a slash. No warning.
bin="$tmp/bin5"
PATH="$bin:$PATH"
result=1
if run "$bin/" "$tag" && [ -x "$bin/dclean" ] && [ ! -s "$tmp/err" ] && ! grep -q "to your PATH" "$tmp/out"; then
  result=0
fi
check "$result" "install does not warn when its dclean comes first on PATH"

# Case 4: another dclean comes first on PATH. The install warns and names both paths.
bin="$tmp/bin4"
early="$tmp/early"
mkdir -p "$early"
cp "$tmp/build/dclean-$tag-x86_64-apple-darwin/dclean" "$early/dclean"
PATH="$early:$bin:$PATH"
result=1
if run "$bin" "$tag" && [ -x "$bin/dclean" ] &&
  grep -qF "$early/dclean" "$tmp/err" && grep -qF "$bin/dclean" "$tmp/err"; then
  result=0
fi
check "$result" "install warns about a dclean earlier on PATH"

exit "$status"
