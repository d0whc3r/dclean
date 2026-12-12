---
title: Update dclean
description: How the desktop app, dclean web, the terminal UI, and the CLI update to the latest release.
sidebar:
  order: 15
---

Each dclean client checks the latest GitHub release when it starts, and updates itself or tells you about the new version. `[update] auto` in `config.toml` switches this check on or off. It is on by default.

```toml
[update]
auto = false
```

## Contents

- [The desktop app](#the-desktop-app)
- [dclean web](#dclean-web)
- [The terminal UI](#the-terminal-ui)
- [The other CLI commands](#the-other-cli-commands)
- [Update the CLI by hand](#update-the-cli-by-hand)

## The desktop app

Choose **dclean → Check for Updates…** on macOS or **Help → Check for Updates…** on Windows and Linux. This checks for and installs a newer release even when automatic updates are off. If you dismissed the restart notice, choose the same menu item to see it again.

If macOS opens a read-only copy of dclean, quit the app. In Finder, move `dclean.app` from Downloads to Applications and open it there. Then check for updates again.

At start, the app checks the latest release. When a newer version exists, it downloads and installs it in the background. Then a toast shows **dclean X is ready.** with **Restart**. Click **Restart** to start the new version. The toast stays until you close it.

The update is signed, and the app refuses an update whose signature does not match. The macOS app, the AppImage, and the Windows app update this way.

## dclean web

At start, `dclean web` checks the latest release. When a newer version exists, it downloads the CLI in the background and replaces its own binary. Then the UI shows a toast with **Restart**.

**Restart** starts the new version on the same port with the same session token, and the page reloads. While a scan or a cleanup job runs, the server refuses the restart with the status 409. Wait for it to end, and then click **Restart** again.

## The terminal UI

Press `U` to check for and install an update, even with automatic updates off. If a check is running, `U` shows its progress. Once the update is ready, press `U` again to restart.

At start, `dclean tui` checks the latest release. When a newer version exists, it downloads the CLI in the background and replaces its own binary. Then the footer shows `dclean X is ready: press U to restart`.

Press `U` to restore the terminal and start the new version with the same arguments. While a scan or a cleanup job runs, `U` does not restart, and the footer says why.

## The other CLI commands

The other commands, such as `dclean scan`, print one line on stderr when a newer release exists:

```text
dclean X is available. Run dclean update.
```

- The CLI checks at most once a day. The file `update-check` in the config folder holds the time of the last check.
- The CLI prints the line only when stderr is a terminal, and never with `--json`.
- The CLI never replaces its binary on its own.
- `dclean web`, `dclean tui`, `dclean mcp`, `dclean update`, `dclean completions`, `dclean man`, and `dclean scan --stream` print no notice.

## Update the CLI by hand

```sh
dclean update --check
dclean update
```

`dclean update --check` prints the current and the latest version, and installs nothing. `dclean update` downloads the CLI of the latest release for your platform, checks its SHA-256 sum, and replaces the `dclean` binary. It works also when `[update] auto = false`.

A CLI in a folder that you cannot write, such as `/usr/local/bin`, cannot replace itself. Run `sudo dclean update` instead.

When an automatic update fails, the client keeps the current version. `dclean web` and `dclean tui` print the reason on stderr, and the desktop app writes it to its log.
