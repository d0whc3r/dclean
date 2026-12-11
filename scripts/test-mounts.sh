#!/usr/bin/env sh
# Test the mount-point rules against real mounts, without root: in an unprivileged user and mount
# namespace, a tmpfs mount and a bind mount go in a scanned folder, then the ignored tests of
# crates/core/tests/real_mounts.rs and crates/app/tests/real_mounts.rs run against it. Linux only.
# Usage: sh scripts/test-mounts.sh (or make test-mounts).
set -eu

# Fails with the reason and the likely fix when this user cannot mount a filesystem in a user and
# mount namespace, so that the test never passes without running.
probe_namespaces() {
  for tool in unshare mount; do
    if ! command -v "$tool" >/dev/null 2>&1; then
      echo "test-mounts: $tool is not installed; install the packages util-linux and mount" >&2
      exit 1
    fi
  done
  # The tmpfs on /tmp is private to the namespace, which ends at once.
  if ! err="$(unshare --user --map-root-user --mount mount -t tmpfs tmpfs /tmp 2>&1)"; then
    cat >&2 <<EOF
test-mounts: this user cannot mount a filesystem in a user and mount namespace.
'unshare --user --map-root-user --mount mount -t tmpfs tmpfs /tmp' failed: $err
Allow it, then run again:
- the sysctl kernel.unprivileged_userns_clone=1 (Debian kernels) and user.max_user_namespaces > 0;
- the sysctl kernel.apparmor_restrict_unprivileged_userns=0 (Ubuntu 23.10 and later);
- in a container, a seccomp profile and an AppArmor profile that allow unshare, mount, and umount2.
EOF
    exit 1
  fi
}

# Runs in the namespace: builds the mounts in "$1/scan", then runs each test binary after "$1".
inside() {
  scan="$1/scan"
  modules="$scan/app/node_modules"
  mkdir -p "$modules/tmpfs" "$modules/bind" "$1/other"
  echo '{}' >"$scan/app/package.json"
  head -c 4096 /dev/zero >"$modules/own.bin"
  mount -t tmpfs tmpfs "$modules/tmpfs"
  head -c 1048576 /dev/zero >"$modules/tmpfs/on-mount.bin"
  # ponytail: the bind source is on another tmpfs, because the scan compares st_dev only
  # (crates/core/src/tree.rs:404) and crosses a bind mount of the same filesystem. Bind a folder of
  # the same filesystem and test that case when the scan reads the mount table.
  mount -t tmpfs tmpfs "$1/other"
  mkdir "$1/other/data"
  head -c 1048576 /dev/zero >"$1/other/data/on-mount.bin"
  mount --bind "$1/other/data" "$modules/bind"
  # A Trash in the temp folder, so that a failed refusal never moves a file to the real Trash.
  tmp="$1"
  shift
  for bin in "$@"; do
    DCLEAN_MOUNT_TEST_DIR="$scan" XDG_DATA_HOME="$tmp/xdg" "$bin" --ignored
  done
  exit 0
}

if [ "${1:-}" = --inside ]; then
  shift
  inside "$@"
fi

if [ "$(uname -s)" != Linux ]; then
  echo "test-mounts: Linux only" >&2
  exit 1
fi
probe_namespaces

# Cargo builds the test binaries outside the namespace, as the user, so that the namespace does not
# own a file of the target folder or the cargo home.
root="$(cd "$(dirname "$0")/.." && pwd)"
build() {
  bin="$(cd "$root" && cargo test --locked -p "$1" --test real_mounts --no-run --message-format=json |
    sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1)"
  if [ -z "$bin" ]; then
    echo "test-mounts: cargo did not build the test binary real_mounts of $1" >&2
    exit 1
  fi
  echo "$bin"
}
core_bin="$(build dclean-core)"
app_bin="$(build dclean-app)"

# The mounts end with the namespace; the files of the temp folder are the user's.
tmp="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
unshare --user --map-root-user --mount sh "$0" --inside "$tmp" "$core_bin" "$app_bin"
