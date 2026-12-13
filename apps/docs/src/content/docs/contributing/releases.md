---
title: Release process
description: How release-please makes a release from conventional commits.
sidebar:
  order: 4
---

release-please makes each release from the conventional commits on `main`. You do not tag by hand.

## Commit messages

Use [conventional commits](https://www.conventionalcommits.org/):

| Prefix                                         | Version change           |
| ---------------------------------------------- | ------------------------ |
| `feat:`                                        | Minor version.           |
| `fix:`                                         | Patch version.           |
| `docs:`, `chore:`, `refactor:`, `test:`, `ci:` | No release of their own. |

Before 1.0.0, a breaking change bumps the minor version.

## Steps

1. The Release workflow (`.github/workflows/release.yml`) opens or updates the release pull request on each push to `main`.
2. A job of the same run adds the matching `Cargo.lock` to the release pull request.
3. When you merge the release pull request, release-please creates the tag `vX.Y.Z` and the GitHub release.
4. The same run builds and attaches the files:
   - the CLI for Linux x86_64 (`x86_64-unknown-linux-musl`, a static binary) and macOS arm64 and x86_64, as `dclean-<tag>-<target>.tar.gz`, and for Windows x86_64, as `dclean-<tag>-x86_64-pc-windows-msvc.zip`,
   - the AppImage for Linux,
   - the macOS app as an `.app.tar.gz` for each arch,
   - the NSIS installer for Windows, `dclean-desktop-<tag>-x86_64-setup.exe`,
   - `install.sh`.

   All builds run on Linux: cargo-zigbuild builds the static Linux CLI, cargo-zigbuild and a macOS SDK build the macOS files, and cargo-xwin builds the Windows files.

5. The `updater` job signs the macOS `.app.tar.gz` files, the AppImage, and the Windows installer with the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and attaches their `.sig` files and `latest.json`. The desktop app reads `latest.json` of the latest release (`.github/scripts/updater-manifest.sh` writes it), and checks the signature with the public key in `tauri.conf.json`. Each signature carries the version, because `requireSignedVersion` is on.

To build and attach the files of a tag that exists, for example after a failed build, run the Release workflow by hand with the `tag` input.

All builds run on Linux. The macOS builds use cargo-zigbuild and a macOS SDK.

## Config

`release-please-config.json` and `.release-please-manifest.json` hold the config. release-please writes the version to `Cargo.toml` and `package.json`.
