---
title: MCP tools
description: The tools of the dclean MCP server, their arguments, and what they return.
sidebar:
  order: 5
---

`dclean mcp` serves these tools over stdio. It starts only when `[mcp] enabled = true`. Read [Use dclean from an AI client](/dclean/guides/mcp/) to set it up. The source is `crates/mcp/src/lib.rs`.

## Read tools

| Tool | Arguments | Result |
| --- | --- | --- |
| `scan` | `path` | The summary (`total_bytes`, `entries`, `unreadable`, `unreadable_paths`, `cleanable_bytes`, `candidates`), the 20 biggest children, and the cleanable artifacts (path, size in bytes, `rule_id`, safety, restore). |
| `list_caches` | none | The global tool caches that exist on this machine (path, size in bytes, `rule_id`, safety, restore), largest first. |
| `list_worktrees` | `check_prs` (optional) | The linked Git worktrees of the last `scan` (path, branch, head, repo, size in bytes), largest first, each with its state and the evidence of the state. Only `integrated` and `pr_merged` worktrees are finished. With `check_prs = true`, it reads the GitHub pull requests with `gh` first. It never removes a worktree. |
| `list_rules` | none | Every rule, also the disabled ones: id, name, ecosystem, safety, kind, markers, dirs, paths, `clean_cmd`, restore, `enabled`, and what the last scan found. |
| `explain_path` | `path` | The rule that matches the path, its safety and restore text, its size in the last scan, whether the config protects or ignores it, and `git_state` when the path is a Git checkout or inside one: the changed and untracked files in the path, the stashes and commits not pushed when the path is the checkout, and `work`, the text that names that work. A repository whose config defines a filter driver or a git-lfs extension gives `unknown` with the reason. |
| `list_apps` | none | The installed apps: id, name, version, path, source (`bundle`, `desktop`, `flatpak`, `snap`, `brew`, `deb`, `rpm`, `pacman`, or `appimage`), package, and scope. |
| `plan_uninstall` | `id` | The dry run of the uninstall of an app: the app and its leftovers, each with path, size in bytes, confidence, and `needs_root`. A flatpak or a snap has its package manager command in `command`. It changes nothing. |

## Write tools

| Tool | Arguments | Effect |
| --- | --- | --- |
| `propose_rule` | `id`, `name`, `ecosystem`, `safety`, `markers`, `dirs`, `paths`, `clean_cmd`, `restore` | Writes `rules.d/proposed-<id>.toml` with `enabled = false`. A project rule needs `markers` and `dirs`. A global rule needs `paths`. It never overwrites a file. |
| `trash` | `paths` | Moves candidates of the last `scan` or `list_caches` to the Trash. Works only when `allow_trash = true`. Refuses a path in a Git checkout that holds work that the Trash would lose, or whose Git state is unknown or cannot be read: the user moves it from the UI after a confirmation. Records each cleanup in the history of the app. Returns the result for each path and the bytes freed. |
| `uninstall` | `paths` | Moves items of the last `plan_uninstall` result to the Trash, one job per item. Works only when `allow_trash = true`. An item that needs root, or that changed since the plan, fails. Records each move in the history of the app. Returns the jobs. |

## GUI tools

These tools drive the open desktop app or `dclean web` through the socket `gui.sock`. They need `gui_link = true`, which is the default.

| Tool | Arguments | Effect |
| --- | --- | --- |
| `gui_state` | none | Shows the section, the sections, the root, the filters, and the selection of the UI. |
| `gui_navigate` | `section` | Switches the UI to a section. `gui_state` lists the section ids. |
| `gui_set_filter` | `query`, `safety`, `ecosystem`, `min_bytes` | Sets the filters of the Cleanup tab. A missing field keeps that filter. |
| `gui_select` | `paths` | Selects candidates in the UI, so you can review and clean them there. |
| `gui_rescan` | `root` | Makes the app scan again. Without `root`, it scans its current root. |

## Limits

- The server never deletes permanently.
- The server never runs a clean command.
- In a path argument, `~/` is the home folder.
