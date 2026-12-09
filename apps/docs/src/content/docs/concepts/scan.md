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

## Project groups

"Group by project" in the desktop app and in `dclean web`, the `g` key of `dclean tui`, and `dclean scan --group-by project` use the same project group for each artifact. The scan comparison totals the cleanable bytes by the same group.

- **Git**: the artifact is in a Git checkout. The group is the repository, so the main checkout and each [linked worktree](https://git-scm.com/docs/git-worktree) form one project, also when a worktree is in another folder or the scan reads only the worktree. The packages of a monorepo roll up to their repository. A submodule and a nested repository are projects of their own, and two clones are two projects, also with the same folder name or remote. Each group lists its checkouts, each with its path, its artifacts, and its total.
- **Project folder**: there is no valid Git repository. The group is the folder of the marker that the rule matched, for example the folder of `package.json`.
- **Folder**: a global cache, or an artifact without a marker. The group is its parent folder.

dclean finds the repository from the files that Git keeps in each checkout: the `.git` folder or file, and the `commondir` and `HEAD` files of the [repository layout](https://git-scm.com/docs/gitrepository-layout). It reads them once for each checkout, at the end of the scan. It runs no `git` command, makes no network request, and reads no folder that the scan did not read, except the folders above the scan root up to the first `.git`, and the Git folder that a `.git` file or a `commondir` file names, which can be outside the scan. When the Git files are missing, unreadable, or invalid, the group falls back to the project folder or the folder, and the app shows why.

A group only arranges the list. Protect, a cleanup, and a clean command still act on each artifact and its own project folder, and each cleanup checks its artifact again before it acts.

The project folder is the fallback without Git because the rules already find it, so it costs no extra read and keeps a monorepo without Git in one group for each package. Against the folder of each artifact alone, Git groups put a repository and its worktrees in one group. In a scan of a home folder with 4.5 million entries, the same 15 artifacts made 15 folder groups and 5 project groups: 3 repositories joined artifacts of more than one checkout, and 1 artifact without Git kept its project folder. Three release runs of `dclean scan ~ --json` each, alternated, gave these numbers:

|                     | Folder groups (before) | Project groups |
| ------------------- | ---------------------- | -------------- |
| Median scan time    | 65.0 s                 | 67.1 s         |
| Highest peak memory | 920 MB                 | 923 MB         |

## Sizes

dclean shows sizes in binary units: 1 KiB is 1024 bytes. The size of a folder includes everything in it.
