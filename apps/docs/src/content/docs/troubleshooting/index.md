---
title: Troubleshooting
description: Fixes for common problems with the dclean CLI, the UI, and the MCP server.
sidebar:
  order: 1
---

Find your problem in the list below. If it is not here, open an issue on [GitHub](https://github.com/d0whc3r/dclean/issues).

## `dclean: command not found`

`install.sh` puts the binary in `~/.local/bin`, or in `DCLEAN_BIN_DIR`. Add that folder to your `PATH`.

## `install.sh` cannot download the release

Check these causes:

- The machine cannot reach `github.com` or `raw.githubusercontent.com`. Check the proxy and the firewall.
- The tag does not exist. Find the tags on the [releases page](https://github.com/d0whc3r/dclean/releases).
- The release has no archive for your platform yet. A release attaches its files some minutes after the tag.

When the SHA-256 sum does not match, the download is broken. Run the command again.

## The scan shows unreadable entries

The scan counts each entry that it cannot read, for example a folder of another user. It goes on with the rest. Unreadable entries are not in the sizes.

## A folder is missing from the cleanup list

Check these causes:

- The folder or a parent is in `protected`, or the folder is in `ignored`. Run `dclean config show`.
- The rule of the folder is switched off. Run `dclean rules`.
- The marker file of the rule is not next to the folder.
- The folder is on another mount point than the scanned folder.

## The cleanup of a folder fails with "changed"

dclean refuses a folder that changed after the scan, for example a folder that a build wrote again. Scan again, then clean.

## `dclean mcp` does not start

Set `enabled = true` in the `[mcp]` table of `config.toml`. The server starts only then.

## The `gui_*` tools say that the UI is not open

Open the desktop app or run `dclean web`, and keep it open. Check that `gui_link` is not `false` in `config.toml`. Only one app can serve `gui.sock`. A second app runs without the link and logs the reason.

## The web UI answers 401 or 403

The status 401 means that the session token is missing. Open the full URL that `dclean web` printed. The status 403 means that the `Host` header is not `127.0.0.1:PORT` or `localhost:PORT`. Use one of those addresses.

## dclean refuses to load the config

dclean refuses an unknown key in `config.toml`. Compare your file with the [config reference](/dclean/reference/config/), or rename the file and run `dclean config init`.
