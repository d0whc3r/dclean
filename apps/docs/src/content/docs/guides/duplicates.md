---
title: Find duplicate files
description: Find groups of files with the same content, keep a reference copy, and move the other copies to the Trash.
sidebar:
  order: 12
---

The **Duplicates** tab and `dclean duplicates` find groups of files with the same content under a folder. You pick the copies to move to the Trash. Each group keeps at least one copy.

![The Duplicates tab, with groups of files that have the same content](../../../assets/screenshots/duplicates-dark.png)

## Find the duplicates

1. Open the **Duplicates** tab. To start from a folder of the Explorer, use **Find duplicates here** in its menu.
2. Type the folder to read. An empty field reads the folder of the scan.
3. Optional: add reference folders with **Add reference**. A copy in a reference folder never moves.
4. Set **Smallest file, MiB**. The default is 1 MiB.
5. Click **Find duplicates**.

The search reads only when you ask. It does not follow symlinks, stays on the device of each folder, and skips the protected and ignored paths. It compares the files in three stages: the size, the SHA-256 hash of the first 64 KiB, and the SHA-256 hash of the whole file. Files that are hard links of one file share one copy on disk, so dclean lists them apart. Moving one of them frees nothing.

## Pause and resume a search

A long search shows its progress, with **Pause** and **Cancel**.

- **Pause** stops the search and keeps the hashes that it read. The paused search stays for 7 days, also after a restart of the app.
- **Resume** continues the paused search with the same folders and the same smallest size. It reads again only the files that changed since the pause.
- **Cancel** stops the search and deletes the paused search.

## Move copies to the Trash

1. Filter the groups by path, **Category**, **Size range**, or age, and pick a **Group by**.
2. Select the copies to move. **Select copies with a reference** selects every copy outside the reference folders, in each group that has a reference copy.
3. Click **Move to Trash** and confirm.

Each copy becomes a job. Before it moves a copy, the job checks that:

- the copy is not a reference copy,
- the copy is still the file that the search saw: the same device, inode, size, and modification time,
- another copy of the group is still unchanged.

A copy that fails a check stays, and the job shows why. dclean records each move in the [history](/dclean/guides/history/) with the rule `duplicate` and the safety level `caution`, because the same content is not always redundant.

## In the terminal

```sh
dclean duplicates ~/Pictures --reference ~/Pictures/originals --min-size 1M
dclean duplicates ~/Pictures --trash ~/Pictures/copy/a.jpg
```

Without a folder, `dclean duplicates` reads [the start folder](/dclean/reference/config/#scan). `--reference` marks a folder whose copies `--trash` never moves. `--min-size` sets the smallest file, such as `100K` or `1G`, and the default is `1M`. `--trash PATH` moves one member of a group to the Trash; repeat it for more files. dclean asks before the move, unless you add `--yes`. Add `--json` for output that a script can read.
