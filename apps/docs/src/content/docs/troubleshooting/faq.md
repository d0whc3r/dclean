---
title: FAQ
description: Answers to common questions about dclean.
sidebar:
  order: 2
---

## Is it safe to delete `node_modules` or `target`?

Yes, for the rules with the level `safe`. Your tools write these folders again on the next install or build. The UI shows how each folder comes back. Read [the safety model](/dclean/concepts/safety/).

## Can I undo a cleanup?

Yes, when you moved the folder to the Trash. Restore it from the Trash. A permanent delete has no undo.

## Does dclean send data anywhere?

No. The scan, the UI, and the MCP server run on your machine. `dclean web` listens on `127.0.0.1` only. To check for an update, dclean reads the latest release from GitHub at start. Set [`[update] auto = false`](/dclean/reference/config/#update) to switch this off.

## Does dclean run on Windows?

Yes. dclean supports macOS, Linux, and Windows x86_64.

## Why does dclean show less space than `du`?

dclean counts a file with hard links once. It does not follow symlinks or cross mount points.

## Where is the config?

In `$XDG_CONFIG_HOME/dclean`, or else `~/.config/dclean`. On Windows, `~` is `%USERPROFILE%`. `dclean config path` prints it.

## Can an AI client delete my files?

No. The MCP server can move candidates to the Trash only when you set `allow_trash = true`. It never deletes permanently and never runs a clean command.
