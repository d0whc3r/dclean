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

6. The `aur` job sets `pkgver` and `sha256sums_x86_64` of `packaging/aur/dclean-bin/PKGBUILD` from the release, writes `.SRCINFO` with `makepkg --printsrcinfo` in the official `archlinux` image, and pushes both to the AUR package [`dclean-bin`](https://aur.archlinux.org/packages/dclean-bin) with the secret `AUR_SSH_PRIVATE_KEY`. `.github/scripts/aur-publish.sh` does these steps. When the secret is missing, the job fails with a message that names it. The job pushes nothing for a tag older than the AUR version. When it pushes the same version again with another `PKGBUILD`, it raises `pkgrel`.

To build and attach the files of a tag that exists, for example after a failed build, run the Release workflow by hand with the `tag` input.

All builds run on Linux. The macOS builds use cargo-zigbuild and a macOS SDK.

## Set up the AUR package

The `aur` job needs an AUR account that maintains `dclean-bin`. Do these steps once, by hand:

1. Make an SSH key for the AUR only, with no passphrase: `ssh-keygen -t ed25519 -N '' -C dclean-aur -f aur_ed25519`.
2. Create an account on [aur.archlinux.org](https://aur.archlinux.org/register), and add the content of `aur_ed25519.pub` as its SSH public key in **My Account**.
3. In the GitHub repository, open **Settings > Secrets and variables > Actions**, and add the secret `AUR_SSH_PRIVATE_KEY` with the content of `aur_ed25519`.
4. Do steps 1 to 3 before the next release. Its `aur` job pushes to `ssh://aur@aur.archlinux.org/dclean-bin.git`, and that first push creates the package `dclean-bin` on the AUR.
5. Delete the local copy of `aur_ed25519`.

The [AUR submission guidelines](https://wiki.archlinux.org/title/AUR_submission_guidelines) describe the account and the push.

## Config

`release-please-config.json` and `.release-please-manifest.json` hold the config. release-please writes the version to `Cargo.toml` and `package.json`.
