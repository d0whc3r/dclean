---
title: Release process
description: How release-please makes a release from conventional commits.
sidebar:
  order: 4
---

release-please makes each release from the conventional commits on `main`. You do not tag or build by hand.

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
   - the CLI for Linux and macOS, as `dclean-<tag>-<target>.tar.gz`,
   - the AppImage and the `.deb` for Linux,
   - the macOS app as a `.dmg` and an `.app.tar.gz`,
   - `install.sh`.

All builds run on Linux. The macOS builds use cargo-zigbuild and a macOS SDK.

## Config

`release-please-config.json` and `.release-please-manifest.json` hold the config. release-please writes the version to `Cargo.toml` and `package.json`.
