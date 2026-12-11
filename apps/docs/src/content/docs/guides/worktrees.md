---
title: Remove finished Git worktrees
description: See the linked Git worktrees that the scan finds, check their pull requests, and remove the finished ones.
sidebar:
  order: 14
---

A [linked worktree](https://git-scm.com/docs/git-worktree) is an extra checkout of a Git repository in its own folder. dclean lists the linked worktrees that the scan finds, with the state of each one. It removes a worktree only when its work is in the default branch.

## What the scan finds

The scan finds the linked worktrees of each repository that it reads. It also looks two levels deep in the folders where tools keep worktrees outside the projects: `$CODEX_HOME/worktrees` (`~/.codex/worktrees` by default) and `~/conductor/workspaces`. A worktree in another folder shows when the scan holds its main repository, for example the `.claude/worktrees/<name>` folders of Claude Code.

Each worktree has a state from local Git:

| State | Meaning | Can go |
| --- | --- | --- |
| Integrated | The head is in the default branch, or its changes are, after a rebase or a squash merge. | Yes |
| PR merged | The GitHub pull request of the branch is merged. | Yes |
| PR closed | The pull request is closed without a merge. | No |
| PR open | The pull request is open. | No |
| Pushed | A remote has its commits, but the default branch does not. | No |
| Not pushed | It has commits that no remote has. | No |
| Dirty | It has changes, untracked files, or an operation in progress. | No |
| Locked | `git worktree lock` holds it. | No |
| Blocked | The config of the repository, or of a submodule, defines a filter driver (`filter.*`), which `git status` would run, or a git-lfs extension (`lfs.extension.*`), which git-lfs would run. dclean does not check it. | No |
| Unknown | A check failed, ran past its time limit, or was cancelled. | No |

A scan never reads the network. The PR states come only from a check of the pull requests with [`gh`](https://cli.github.com/), which you start yourself.

Two rules report broken worktrees in Cleanup. `git-worktree-prunable` finds a worktree entry whose folder is gone. A lock, an operation in progress, commits that no remote has, or a filter driver in the repository config blocks the entry. Its clean command `git worktree remove <path>` removes only that entry. `git-worktree-orphan` finds a folder whose `.git` file points to a missing worktree entry. dclean only reports it.

## In the UI

Open **Cleanup**, and then the **Worktrees** tab. The table lists the linked worktrees, finished ones first, with the state, its evidence, the branch, and the repository. Filter by text, **State**, or **Repository**, and group by repository or by state.

1. Click **Check PRs** to read the pull request of each pushed worktree with `gh`.
2. Select the finished worktrees. Only an integrated or merged worktree can be selected. **Select all finished worktrees shown** selects each one that the filters show.
3. Click **Remove**. The confirmation lists each worktree with its evidence. Tick the option to also delete the local branches if you want that.

dclean removes each worktree with `git worktree remove`, which refuses changes and untracked files. Before it removes a worktree, it reads the state again. The worktree must still be integrated, or still at the same commit when its pull request was merged. A branch deletion uses `git branch -d`, which keeps a branch that is not merged.

The build artifacts inside a worktree that is not finished stay in the Cleanup list, so you can clean them and keep the checkout.

## In the terminal UI

The **Worktrees** tab of `dclean tui` (key `9`) lists the linked worktrees with their size, state, branch, and path. Press `P` to check the pull requests with `gh`, and `Enter` to show the evidence of a worktree.

## In the CLI

```sh
dclean worktrees ~/projects
dclean worktrees ~/projects --check-prs
dclean worktrees ~/projects --remove ~/projects/app-feature --delete-branch
```

`dclean worktrees` scans the folder and lists its linked worktrees with their states and evidence. Without a folder, it scans [the start folder](/dclean/reference/config/#scan). `--check-prs` reads the pull requests with `gh`. `--remove PATH` removes a worktree that is integrated or whose pull request is merged; repeat it for more worktrees. `--delete-branch` also deletes the local branch. dclean asks before the removal, unless you add `--yes`.
