---
title: Install
description: Install the dclean CLI and the desktop app on macOS, Linux, or Windows.
sidebar:
  order: 1
---

dclean runs on macOS, Linux, and Windows. Each GitHub release has the CLI and the desktop app, one file for each platform.

## Install the CLI

On macOS and Linux, run this command:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh
```

The script downloads the CLI of the latest release for your platform from GitHub, checks its SHA-256 sum, and puts `dclean` in `~/.local/bin`. It needs `curl`, `tar`, and `sha256sum` or `shasum`. When `~/.local/bin` is not in your `PATH`, the script prints the line to add to your shell profile. When another `dclean` comes first in your `PATH`, the script prints a warning with the two paths.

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

To remove the CLI, give `--uninstall` after `sh -s --`:

```sh
curl -fsSL https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh | sh -s -- --uninstall
```

The script removes only `~/.local/bin/dclean`, or `dclean` in `DCLEAN_BIN_DIR` when you set it. It removes the file only when its `--version` output is `dclean <version>`. It keeps the config folder, which also holds the history. `dclean config path` prints that folder.

To read the script before you run it, download it first:

```sh
curl -fsSLO https://raw.githubusercontent.com/d0whc3r/dclean/main/install.sh
less install.sh
sh install.sh
```

Each release also has `install.sh` as a file, next to the archives.

To install by hand, download `dclean-<tag>-<target>.tar.gz` and its `.sha256` file from the [GitHub releases](https://github.com/d0whc3r/dclean/releases), check the sum, and put the `dclean` binary from the archive in a folder of your `PATH`.

On Windows, download `dclean-<tag>-x86_64-pc-windows-msvc.zip` and its `.sha256` file. Check the sum with `Get-FileHash` in PowerShell, extract the archive, and put `dclean.exe` in a folder of your `PATH`.

Each release has the CLI for these platforms:

| Platform             | Target                      | File      |
| -------------------- | --------------------------- | --------- |
| macOS, Apple silicon | `aarch64-apple-darwin`      | `.tar.gz` |
| macOS, Intel         | `x86_64-apple-darwin`       | `.tar.gz` |
| Linux x86_64         | `x86_64-unknown-linux-musl` | `.tar.gz` |
| Windows x86_64       | `x86_64-pc-windows-msvc`    | `.zip`    |

The Linux CLI is linked statically with musl, so it runs on any Linux x86_64 distribution, Alpine included, with no glibc.

## Install the CLI on Arch Linux

The AUR package [`dclean-bin`](https://aur.archlinux.org/packages/dclean-bin) installs the static Linux CLI of the latest release. Install it with an AUR helper, for example `yay`:

```sh
yay -S dclean-bin
```

The package checks the SHA-256 sum of the release file. It installs `dclean` in `/usr/bin`, the license, and the completions for bash, zsh, and fish. The package exists from the first release that has the `x86_64-unknown-linux-musl` file. Update it with your AUR helper, not with `dclean update`, so that pacman keeps the record of the file.

## Update the CLI

Run `dclean update`. It downloads the CLI of the latest release, checks its SHA-256 sum, and replaces the `dclean` binary. Run `dclean update --check` to only compare the versions. [Update dclean](/dclean/guides/updates/) describes the update of each client.

A Linux CLI of v0.3.0 or earlier cannot update itself to the static build. Run `install.sh` once again to install it.

dclean also checks for a newer release by itself:

- `dclean web` and `dclean tui` download the new CLI in the background and replace the binary. Then the web UI shows a toast with **Restart**, and the terminal UI shows `press U to restart`. The restart waits until no scan and no cleanup job runs.
- The other commands print one line on stderr, `dclean X is available. Run dclean update.`, at most once a day and only in a terminal. They never replace the binary.

To switch the check off, set [`[update] auto = false`](/dclean/reference/config/#update). `dclean update` works also then. A CLI in a folder that you cannot write, such as `/usr/local/bin` without `sudo`, cannot replace itself: run `sudo dclean update` instead.

## Install the desktop app

Download the file for your platform from the [GitHub releases](https://github.com/d0whc3r/dclean/releases).

| Platform       | File                                       |
| -------------- | ------------------------------------------ |
| macOS          | `dclean-desktop-<tag>-<target>.app.tar.gz` |
| Linux x86_64   | `dclean-desktop-<tag>-x86_64.AppImage`     |
| Windows x86_64 | `dclean-desktop-<tag>-x86_64-setup.exe`    |

Each file has a `.sha256` file next to it. On macOS, extract the archive and move `dclean.app` to `/Applications`. On Windows, run the installer.

The app updates itself: at start, it downloads and installs a newer release in the background, and then shows a toast with **Restart**.

## Build from source

To build dclean yourself, follow [Set up the project](/dclean/contributing/setup/).

## Next step

Do [your first cleanup](/dclean/getting-started/first-cleanup/).
