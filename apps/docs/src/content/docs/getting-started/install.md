---
title: Install
description: Install the dclean CLI and the desktop app on macOS or Linux.
sidebar:
  order: 1
---

dclean runs on macOS and Linux. Each GitHub release has the CLI and the desktop app. Windows is not supported.

## Install the CLI

Run this command:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh
```

The script downloads the CLI of the latest release for your platform from GitHub, checks its SHA-256 sum, and puts `dclean` in `~/.local/bin`. It needs `curl`, `tar`, and `sha256sum` or `shasum`. When `~/.local/bin` is not in your `PATH`, the script prints the line to add to your shell profile.

Check the install:

```sh
dclean --version
```

To install a specific release, give its tag after `sh -s --`:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh -s -- v0.2.0
```

To install into another folder, set `DCLEAN_BIN_DIR`:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | DCLEAN_BIN_DIR=/usr/local/bin sh
```

To read the script before you run it, download it first:

```sh
curl -fsSLO https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh
less install.sh
sh install.sh
```

Each release also has `install.sh` as a file, next to the archives.

To install by hand, download `dclean-<tag>-<target>.tar.gz` and its `.sha256` file from the [GitHub releases](https://github.com/d0whc3r/dclean/releases), check the sum, and put the `dclean` binary from the archive in a folder of your `PATH`.

The script supports these platforms:

| Platform             | Target                      |
| -------------------- | --------------------------- |
| macOS, Apple silicon | `aarch64-apple-darwin`      |
| macOS, Intel         | `x86_64-apple-darwin`       |
| Linux x86_64         | `x86_64-unknown-linux-gnu`  |
| Linux arm64          | `aarch64-unknown-linux-gnu` |

## Update the CLI

Run `dclean update`. It downloads the CLI of the latest release, checks its SHA-256 sum, and replaces the `dclean` binary. Run `dclean update --check` to only compare the versions. [Update dclean](/dclean/guides/updates/) describes the update of each client.

dclean also checks for a newer release by itself:

- `dclean web` and `dclean tui` download the new CLI in the background and replace the binary. Then the web UI shows a toast with **Restart**, and the terminal UI shows `press U to restart`. The restart waits until no scan and no cleanup job runs.
- The other commands print one line on stderr, `dclean X is available. Run dclean update.`, at most once a day and only in a terminal. They never replace the binary.

To switch the check off, set [`[update] auto = false`](/dclean/reference/config/#update). `dclean update` works also then. A CLI in a folder that you cannot write, such as `/usr/local/bin` without `sudo`, cannot replace itself: run `sudo dclean update` instead.

## Install the desktop app

Download the file for your platform from the [GitHub releases](https://github.com/d0whc3r/dclean/releases).

| Platform     | Files                                                                       |
| ------------ | --------------------------------------------------------------------------- |
| macOS        | `dclean-desktop-<tag>-<target>.dmg`, or the same app as `.app.tar.gz`       |
| Linux x86_64 | `dclean-desktop-<tag>-x86_64.AppImage` or `dclean-desktop-<tag>-x86_64.deb` |

Each file has a `.sha256` file next to it.

The macOS app and the AppImage update themselves: at start, the app downloads and installs a newer release in the background, and then shows a toast with **Restart**. The `.deb` does not update itself; install the new `.deb` of the release.

## Build from source

To build dclean yourself, follow [Set up the project](/dclean/contributing/setup/).

## Next step

Do [your first cleanup](/dclean/getting-started/first-cleanup/).
