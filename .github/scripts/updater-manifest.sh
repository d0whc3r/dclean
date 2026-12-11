#!/usr/bin/env bash
# Write latest.json, the manifest of tauri-plugin-updater, from the signed desktop bundles of a
# release: the macOS .app.tar.gz of each arch, the Linux AppImage, and the Windows NSIS installer.
# Usage: updater-manifest.sh <tag> <dir with the bundles and their .sig files>
set -euo pipefail
tag="$1" dir="$2"
: "${GITHUB_REPOSITORY:?names the owner/repo of the release}"
base="https://github.com/$GITHUB_REPOSITORY/releases/download/$tag"
mac_arm="dclean-desktop-$tag-aarch64-apple-darwin.app.tar.gz"
mac_x64="dclean-desktop-$tag-x86_64-apple-darwin.app.tar.gz"
linux="dclean-desktop-$tag-x86_64.AppImage"
windows="dclean-desktop-$tag-x86_64-setup.exe"
jq -n \
  --arg version "${tag#v}" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg mac_arm_url "$base/$mac_arm" --rawfile mac_arm_sig "$dir/$mac_arm.sig" \
  --arg mac_x64_url "$base/$mac_x64" --rawfile mac_x64_sig "$dir/$mac_x64.sig" \
  --arg linux_url "$base/$linux" --rawfile linux_sig "$dir/$linux.sig" \
  --arg windows_url "$base/$windows" --rawfile windows_sig "$dir/$windows.sig" \
  '{version: $version, pub_date: $date, platforms: {
    "darwin-aarch64": {url: $mac_arm_url, signature: $mac_arm_sig},
    "darwin-x86_64": {url: $mac_x64_url, signature: $mac_x64_sig},
    "linux-x86_64": {url: $linux_url, signature: $linux_sig},
    "windows-x86_64": {url: $windows_url, signature: $windows_sig}
  }}' >"$dir/latest.json"
echo "$dir/latest.json"
