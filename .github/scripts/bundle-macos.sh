#!/usr/bin/env bash
# Build dclean.app, a .tar.gz of it, and a DMG from a macOS binary built on Linux.
# The Tauri bundler creates macOS bundles only on a macOS host, so this script does it by hand,
# as in crosscheck.
# Usage: bundle-macos.sh <binary> <tag> <target> <output dir>
# MACOS_SIGNING_P12_FILE and MACOS_SIGNING_P12_PASSWORD_FILE name the self-signed certificate of the app.
set -euo pipefail

: "${MACOS_SIGNING_P12_FILE:?names the p12 file of the signing certificate}"
: "${MACOS_SIGNING_P12_PASSWORD_FILE:?names the file with the password of the p12}"

binary="$1" tag="$2" target="$3" out_dir="$4"
readonly CONF="apps/desktop/src-tauri/tauri.conf.json"
readonly ICON="apps/desktop/src-tauri/icons/icon.icns"

name="$(jq -r .productName "$CONF")"
identifier="$(jq -r .identifier "$CONF")"
version="${tag#v}"
executable="$(basename "$binary")"
base="dclean-desktop-$tag-$target"

work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT
app="$work_dir/$name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out_dir"
cp "$binary" "$app/Contents/MacOS/$executable"
chmod 755 "$app/Contents/MacOS/$executable"
cp "$ICON" "$app/Contents/Resources/icon.icns"
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleExecutable</key><string>$executable</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleIdentifier</key><string>$identifier</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET:-11.0}</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# The linker signs only the binary, and macOS calls an app with an unsealed bundle damaged.
# The same certificate in every release keeps the identity of the app, so macOS keeps its permissions after an update.
rcodesign sign \
  --p12-file "$MACOS_SIGNING_P12_FILE" \
  --p12-password-file "$MACOS_SIGNING_P12_PASSWORD_FILE" \
  --code-signature-flags runtime \
  "$app"

# On macOS, tar adds AppleDouble `._*` entries for extended attributes.
COPYFILE_DISABLE=1 tar -C "$work_dir" -czf "$out_dir/$base.app.tar.gz" "$name.app"
# An ISO 9660 image with Rock Ridge (-R) keeps the execute bits, and macOS mounts it like a DMG.
ln -s /Applications "$work_dir/Applications"
xorriso -as mkisofs -quiet -V "$name" -D -l -R -no-pad -o "$out_dir/$base.dmg" "$work_dir"
(cd "$out_dir" && for f in "$base.app.tar.gz" "$base.dmg"; do sha256sum "$f" >"$f.sha256"; done)
