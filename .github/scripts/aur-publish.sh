#!/usr/bin/env bash
# Set packaging/aur/dclean-bin to one release, write its .SRCINFO, and push both to the AUR package
# dclean-bin. Run it from the root of the repository, after the release has its musl CLI file.
# Usage: aur-publish.sh <tag>. Needs the env var AUR_SSH_PRIVATE_KEY, curl, git, ssh, and docker.
set -euo pipefail
tag="$1"
: "${AUR_SSH_PRIVATE_KEY:?Add the secret AUR_SSH_PRIVATE_KEY: the private SSH key of the AUR account that maintains dclean-bin.}"
pkg="$PWD/packaging/aur/dclean-bin"
file="dclean-$tag-x86_64-unknown-linux-musl.tar.gz"
version="${tag#v}"

sum=$(curl -fsSL "https://github.com/d0whc3r/dclean/releases/download/$tag/$file.sha256" | cut -d' ' -f1) || sum=
if [[ ! $sum =~ ^[0-9a-f]{64}$ ]]; then
  echo "The release $tag has no valid $file.sha256." >&2
  exit 1
fi

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
install -m 600 /dev/null "$dir/key"
printf '%s\n' "$AUR_SSH_PRIVATE_KEY" > "$dir/key"
# The Ed25519 host key of the AUR, which https://aur.archlinux.org lists by its fingerprint
# SHA256:RFzBCUItH9LZS0cKB5UE6ceAYhBD5C8GeOBip8Z11+4.
echo 'aur.archlinux.org ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEuBKrPzbawxA/k2g6NcyV5jmqwJ2s+zpgZGZ7tpLIcN' > "$dir/known_hosts"
export GIT_SSH_COMMAND="ssh -i $dir/key -o IdentitiesOnly=yes -o UserKnownHostsFile=$dir/known_hosts -o StrictHostKeyChecking=yes"
git clone ssh://aur@aur.archlinux.org/dclean-bin.git "$dir/aur"
aur="$dir/aur/PKGBUILD"

# The first push finds no PKGBUILD on the AUR. A rerun of an older tag must not downgrade it.
aur_version=$(sed -n 's/^pkgver=//p' "$aur" 2>/dev/null) || aur_version=
if [[ -n $aur_version && $aur_version != "$version" &&
  $(printf '%s\n' "$aur_version" "$version" | sort -V | tail -n 1) == "$aur_version" ]]; then
  echo "dclean-bin is at $aur_version on the AUR, newer than $tag. Nothing to push."
  exit 0
fi
rel=1
if [[ $aur_version == "$version" ]]; then
  rel=$(sed -n 's/^pkgrel=//p' "$aur")
fi
sed -i -e "s/^pkgver=.*/pkgver=$version/" -e "s/^pkgrel=.*/pkgrel=$rel/" \
  -e "s/^sha256sums_x86_64=.*/sha256sums_x86_64=('$sum')/" "$pkg/PKGBUILD"
if [[ -f $aur ]] && cmp -s "$pkg/PKGBUILD" "$aur"; then
  echo "dclean-bin is at $version-$rel on the AUR already."
  exit 0
fi
# The same version with another PKGBUILD is a new release of the package.
if [[ $aur_version == "$version" ]]; then
  sed -i "s/^pkgrel=.*/pkgrel=$((rel + 1))/" "$pkg/PKGBUILD"
fi
# makepkg is only on Arch Linux. It refuses to run as root, so a user of the container runs it.
docker run --rm -v "$pkg:/pkg:ro" \
  docker.io/library/archlinux:base-devel@sha256:4ae23828f35c51930f5c86bb48832100e371907cd9762bd1a1ff5dcee6dae062 bash -c \
  'useradd -m b && cp -r /pkg /home/b/p && chown -R b /home/b/p && cd /home/b/p && su b -c "makepkg --printsrcinfo"' \
  > "$dir/aur/.SRCINFO"

cp "$pkg/PKGBUILD" "$dir/aur/"
cd "$dir/aur"
git add PKGBUILD .SRCINFO
git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
  commit -m "Update to $(sed -n 's/^pkgver=//p' PKGBUILD)-$(sed -n 's/^pkgrel=//p' PKGBUILD)"
# The AUR takes pushes to master only.
git push origin HEAD:master
