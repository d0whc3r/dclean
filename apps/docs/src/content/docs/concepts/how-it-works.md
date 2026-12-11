---
title: How dclean works
description: The flow from a scan to a cleanup, and what dclean checks at each step.
sidebar:
  order: 3
---

dclean finds cleanable folders in four steps: it scans a folder, applies the rules, shows the candidates, and cleans the candidates that you choose. The scan and the review only read. Nothing changes on disk until you clean.

1. **Scan the folder.** The scan reads the folder tree in parallel on all CPU cores. It keeps each entry in one flat list in tree order, so the subtree of an entry is the range of entries that follows it. This keeps memory use low for millions of entries. The scan does not follow symlinks, does not cross mount points, and counts a hard-linked file once. [How the scan works](/dclean/concepts/scan/) gives the details.
2. **Apply the rules.** A project rule finds an artifact folder next to a marker file, for example `target/` next to `Cargo.toml`. A global rule names cache paths, for example `~/.npm/_cacache`, and dclean measures each path that exists on this machine. dclean leaves out the protected and ignored paths. The [rule format](/dclean/reference/rules/) lists the fields.
3. **Review the candidates.** Each match is a candidate with the safety level of its rule: `safe`, `caution`, or `dangerous`. The UI shows how each candidate comes back. Before you clean, the artifact guard checks each project artifact.
4. **Clean.** You pick the candidates and a method. dclean checks each candidate again, cleans it, updates the sizes, and records the cleanup in the history.

## The artifact guard

The guard checks a project artifact before you select it and again when its cleanup starts.

- **Tracked**: Git tracks files in the folder. dclean refuses to clean it and names the first files.
- **Busy**: a build or an install uses the folder now, for example a Cargo build that holds its lock file. dclean refuses to clean it.
- **Clear**: Git tracks no file in it, and no supported tool uses it.
- **Unknown**: a check could not run, for example outside Git. A bulk selection skips it, but you can clean it on its own.

A bulk selection, such as **Select all shown**, takes only the clear candidates.

## The cleanup methods

| Method | What it does |
| --- | --- |
| Move to Trash | Moves the folder to the Trash. This is the default. You can restore the folder from the Trash. |
| Run the clean command | Runs the official clean command of the rule, for example `cargo clean`. A project rule runs it in the project folder, and a global rule runs it in your home folder. |
| Delete permanently | Removes the folder. The UI and the CLI ask for a confirmation first. You cannot undo it. |

Before each method, dclean checks that the path is still a candidate of the last scan or of the tool caches. It also checks that the folder still has the device and inode (`dev` and `ino`) that the scan saw. It refuses a folder that changed, was replaced, or is now a symlink. [The safety model](/dclean/concepts/safety/) lists every check.

## The sizes after a cleanup

When a cleanup ends, dclean subtracts the freed bytes from the folder and from each folder above it. The Explorer, the totals, and the candidates show the new sizes without a new scan. After a clean command, dclean measures what is left of the folder.

A move to the Trash frees space only when you empty the Trash. A file with a hard link outside the folder keeps its blocks after the cleanup, so the UI marks such a size as different from what a cleanup frees.

## The history

dclean records each cleanup of the app, the CLI, and the MCP server in `history.db` in the config folder. Each record has the time, the path, the method, the freed bytes, the result, the error, the rule, the ecosystem, the project, the safety level, and the command. The History and Analysis tabs and the `dclean history` and `dclean analysis` commands read it. Read [Review the history](/dclean/guides/history/).

## Related pages

- [Your first cleanup](/dclean/getting-started/first-cleanup/)
- [Use the desktop app](/dclean/guides/desktop/)
- [Use the CLI](/dclean/guides/cli/)
- [Clean tool caches](/dclean/guides/tool-caches/)
- [Protect and ignore folders](/dclean/guides/protect-and-ignore/)
