---
title: Your first cleanup
description: Scan a projects folder, read the result, and move artifacts to the Trash.
sidebar:
  order: 2
---

This page shows a first cleanup with the CLI and with the UI. The scan only reads. Nothing changes on disk until you clean.

## Scan with the CLI

1. Scan your projects folder:

   ```sh
   dclean scan ~/projects
   ```

2. Read the output. The first line gives the total size, the number of entries, and the number of unreadable entries. Then come the biggest entries and the cleanable artifacts. Each artifact line shows the size, the safety level, the rule id, and the path.

3. Show the global tool caches:

   ```sh
   dclean caches
   ```

`dclean scan` only shows what it found. To clean one path, run `dclean clean <path>`, which moves it to the Trash. To review and clean many folders, use the desktop app or the web UI.

## Clean with the UI

![The Cleanup tab, with the cleanable folders, their rules, and their safety levels](../../../assets/screenshots/cleanup-dark.png)

1. Start the web UI with `dclean web`, or open the desktop app.
2. Start a scan. Without a folder, the app scans [the start folder](/dclean/reference/config/#scan): the first of `scan.roots`, else the folder where dclean runs, else a likely project folder such as `~/projects`.
3. Open the **Cleanup** tab. It lists each artifact with its rule, its safety level, and how it comes back.
4. Select the folders to clean.
5. Click **Move to Trash**. **Delete permanently** asks for a confirmation first.
6. Open the **History** tab to see what you cleaned and how much space you got back.

If you clean something by mistake, restore it from the Trash.

## Next steps

- Learn [the safety levels](/dclean/concepts/safety/).
- [Protect a folder](/dclean/guides/protect-and-ignore/) that dclean must never propose.
- [Add your own rules](/dclean/guides/custom-rules/).
