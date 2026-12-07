---
title: How the scan works
description: How dclean measures a folder and finds the artifacts that rules match.
sidebar:
  order: 1
---

The scan reads a folder tree in parallel and builds one compact list of entries. Then the rules find the artifacts in that list. The scan only reads. It never changes a file.

## Measure the tree

- The scan uses all CPU cores.
- It measures the space on disk of each file: the allocated blocks, not the file length.
- It does not follow symlinks.
- It does not cross into another mount point.
- It counts a file with hard links once, by its device and inode.
- It counts an entry that it cannot read as unreadable, and goes on.

The scan keeps each entry in one flat list in tree order. This keeps memory use low, so a scan of millions of entries stays fast.

## Find the artifacts

A project rule has markers and folder names. A folder is an artifact when its name is in the `dirs` of a rule, and an entry next to it matches a marker of that rule. For example, `target/` is a Cargo artifact only when `Cargo.toml` is next to it. A marker such as `*.py` matches any name with that ending.

A global rule names cache paths. dclean measures each path that exists on this machine.

dclean leaves out the protected and ignored paths of the config.

## Sizes

dclean shows sizes in binary units: 1 KiB is 1024 bytes. The size of a folder includes everything in it.
