---
title: Safety model
description: The safety levels of the rules and the checks that dclean does before it cleans.
sidebar:
  order: 2
---

The safety model of dclean has three parts: safety levels on each rule, reversible actions by default, and checks before each action.

## Safety levels

| Level       | Meaning                                                                     |
| ----------- | --------------------------------------------------------------------------- |
| `safe`      | The tool writes the folder again on its own, for example on the next build. |
| `caution`   | The folder comes back only after a large download, or you lose local state. |
| `dangerous` | You can lose data.                                                          |

Each rule also has a `restore` text. The UI shows it next to each candidate, so you know how the folder comes back.

## Actions

| Action | Undo |
| --- | --- |
| Move to Trash | Restore the folder from the Trash. This is the default. |
| Run the official clean command | The tool decides what to remove. For example, `pnpm store prune` removes only unused packages. |
| Delete permanently | No undo. The UI asks for a confirmation. |

The MCP server can only move to the Trash, and only when `allow_trash = true`.

## Checks before an action

- dclean cleans only a path that is a candidate of the last scan or of the tool caches. It refuses any other path.
- dclean checks that the folder still has the device and inode (`dev` and `ino`) that the scan saw. It refuses a folder that changed or was replaced.
- dclean refuses a path that is now a symlink or not a folder. It never follows symlinks.
- dclean refuses a path on the deny list for each action, even when the rule check let it through: the filesystem root and each folder directly in it, such as `/tmp`, your home folder and each folder that holds it, and each system folder, such as `/usr` or `C:\Windows`, and each folder directly in it. The error names the path and the reason. When the home folder is unknown, because `HOME` is empty or not an absolute path, dclean refuses every path. [Custom paths and globs](/dclean/reference/rules/#custom-paths-and-globs) lists the system folders.
- dclean refuses a path with U+FFFD. U+FFFD replaces the bytes of a name that is not valid UTF-8, so it can name another folder. dclean cleans a folder by its exact name on disk, never by the text that the UI shows.
- dclean reads the mount table when a cleanup starts. On macOS and Linux, it refuses a folder that is a mount point or holds one, and the error names the mount point.
- dclean runs a clean command of a project rule in the project folder, and a clean command of a global rule in your home folder.

## What dclean never proposes

- A path in `protected`, or a path inside it.
- A path in `ignored`.
- A folder of a rule that you switched off.
