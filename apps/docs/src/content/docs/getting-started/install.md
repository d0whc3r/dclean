---
title: Install
description: Install the dclean CLI and the desktop app on macOS or Linux.
sidebar:
  order: 1
---

dclean runs on macOS and Linux. Each GitHub release has the CLI and the desktop app. Windows is not supported.

## Install the CLI

The script `install.sh` downloads the CLI of the latest release, checks its SHA-256 sum, and puts it in `~/.local/bin`. The repository is private, so the script uses the GitHub CLI (`gh`) and its login.

1. Log in to GitHub with `gh auth login`.
2. Get `install.sh` from a release or from a clone of the repository, and run it:

   ```sh
   sh install.sh
   ```

3. Make sure that `~/.local/bin` is in your `PATH`.
4. Check the install:

   ```sh
   dclean --version
   ```

To install a specific release, give its tag, for example `sh install.sh v0.2.0`. To use another folder, set `DCLEAN_BIN_DIR`.

The script supports these platforms:

| Platform             | Target                      |
| -------------------- | --------------------------- |
| macOS, Apple silicon | `aarch64-apple-darwin`      |
| macOS, Intel         | `x86_64-apple-darwin`       |
| Linux x86_64         | `x86_64-unknown-linux-gnu`  |
| Linux arm64          | `aarch64-unknown-linux-gnu` |

## Install the desktop app

Download the file for your platform from the [GitHub releases](https://github.com/d0whc3r/dclean/releases).

| Platform     | Files                                                                       |
| ------------ | --------------------------------------------------------------------------- |
| macOS        | `dclean-desktop-<tag>-<target>.dmg`, or the same app as `.app.tar.gz`       |
| Linux x86_64 | `dclean-desktop-<tag>-x86_64.AppImage` or `dclean-desktop-<tag>-x86_64.deb` |

Each file has a `.sha256` file next to it.

## Build from source

To build dclean yourself, follow [Set up the project](/dclean/contributing/setup/).

## Next step

Do [your first cleanup](/dclean/getting-started/first-cleanup/).
