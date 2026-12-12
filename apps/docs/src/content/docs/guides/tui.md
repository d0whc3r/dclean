---
title: Use the terminal UI
description: Find and clean caches in your terminal with dclean tui.
sidebar:
  order: 3
---

`dclean tui` opens the dclean UI in your terminal. It has the tabs of the [desktop app](/dclean/guides/desktop/) and a jobs panel. Use it over SSH or on a machine without a desktop.

```text
 dclean [1 Overview] 2 Explorer  3 Cleanup  4 Caches  5 Rules  6 History  7 Apps  8 MCP  9 Worktrees
+ Overview --------------------------------------------------------------------------------------------------+
|Root:        /home/u                                                                                        |
|Scanned:     20.0 GiB in 120000 entries (1.5 s), 3 unreadable                                               |
|Reclaimable: 13.0 GiB                                                                                       |
|Cleanable:   10.0 GiB in 2 candidates                                                                       |
|Tool caches: 1.0 GiB in 1 caches                                                                            |
|Trash:       2.0 GiB in 7 items, E empties it                                                               |
|Disk:        [#         ] 17% used, 412.0 GiB free of 500.0 GiB                                             |
|In progress: | reclaiming 2.0 GiB (1 job)                                                                   |
|Freed:       0 B this session; 2.1 GiB in Trash (pending empty)                                             |
|                                                                                                            |
|By ecosystem (Enter opens Cleanup):                                                                         |
|  Cargo      [################]    8.0 GiB                                                                  |
|  Node.js    [####            ]    2.0 GiB                                                                  |
|  Gradle     [#               ]    1.0 GiB                                                                  |
|                                                                                                            |
|Largest candidates:                                                                                         |
|     8.0 GiB  Cargo      /home/u/code/dclean/target                                                         |
|     2.0 GiB  Node.js    /home/u/code/web/node_modules                                                      |
|                                                                                                            |
|                                                                                                            |
|                                                                                                            |
|                                                                                                            |
+------------------------------------------------------------------------------------------------------------+
+ Jobs (J) --------------------------------------------------------------------------------------------------+
|trash   /home/u/code/web/node_modules  ok, 2.1 GiB freed                                                    |
|trash   /home/u/code/web/node_modules  queued                                                               |
+------------------------------------------------------------------------------------------------------------+
 Enter open  r rescan  v volumes  E empty Trash  J jobs  ? help  q quit  [#       ] / 412.0 GiB free, 17% used
```

## Start the terminal UI

```sh
dclean tui
dclean tui ~/projects
```

The UI scans the folder first. Without a folder, it scans [the start folder](/dclean/reference/config/#scan). Press `q` to quit.

## Update the terminal UI

Press `U` to check for and install an update manually, even when automatic checks are off.

At start, `dclean tui` checks the latest GitHub release. When a newer version exists, it downloads the CLI in the background and replaces its binary. The footer then shows `dclean X is ready: press U to restart`. Press `U` to restore the terminal and start the new version with the same arguments. While a scan or a cleanup job runs, `U` does not restart, and the footer says why. To switch the check off, set [`[update] auto = false`](/dclean/reference/config/#update).

## Options

| Option       | Effect                                                         |
| ------------ | -------------------------------------------------------------- |
| `PATH`       | Scan this folder instead of the start folder.                  |
| `--no-mouse` | Do not capture the mouse, so that you can select text with it. |

## Tabs

| Key | Tab | What it shows |
| --- | --- | --- |
| `1` | Overview | The totals, the disk, the space freed, the ecosystems, and the advice. |
| `2` | Explorer | The folders of the scan, largest first, with a size bar for each folder. |
| `3` | Cleanup | The build artifacts that you can clean. |
| `4` | Caches | The global caches of your tools. The UI measures them when you open the tab. |
| `5` | Rules | The cleanup rules. Press `space` to switch a rule on or off. |
| `6` | History | The cleanups of the app, the CLI, and the MCP server, newest first. |
| `7` | Apps | The installed apps with their size, leftovers, total, scope, and kind. |
| `8` | MCP | The MCP settings, the calls of AI clients by tool and day, and recent calls. |
| `9` | Worktrees | The linked Git worktrees of the scan, with the size, state, and branch of each. Press `P` to read their pull requests with `gh`. |

In the Overview, `j` and `k` select an ecosystem or a recommendation. `Enter` opens Cleanup filtered to the ecosystem or to the project, or Rules filtered to the failing rule.

The Jobs panel shows each cleanup while it runs. Press `J` to move to the panel, and press `c` to cancel the selected job.

## Keys

[Terminal UI keys](/dclean/reference/tui-keys/) lists every key, for all tabs and for each tab.

| Key              | Action                                            |
| ---------------- | ------------------------------------------------- |
| `j`, `k`, arrows | Move the selection.                               |
| `Enter`          | Open a folder, the details, or an Overview row.   |
| `h`, `Backspace` | Go back to the parent folder.                     |
| `space`          | Mark a candidate.                                 |
| `a`              | Mark all the candidates, or none.                 |
| `d`              | Move the marked candidates to the Trash.          |
| `D`              | Delete the marked candidates permanently.         |
| `x`              | Run the clean command of the rule.                |
| `g`              | In Cleanup, group by project, ecosystem, or rule. |
| `i`, `p`         | Ignore or protect the marked candidates.          |
| `E`              | Empty the Trash.                                  |
| `/`              | Filter the list. `eco:js` keeps one ecosystem.    |
| `s`              | Sort by size or by name.                          |
| `r`              | Scan again.                                       |
| `v`              | Pick a mounted volume and scan it.                |
| `Esc`            | Close a dialog, clear the filter, or stop a scan. |
| `?`              | Show all the keys.                                |
| `q`, `Ctrl+C`    | Quit.                                             |

When no candidate is marked, `d`, `D`, and `x` act on the selected candidate.

## MCP

The MCP tab shows the `[mcp]` settings, the command that registers the server, whether the GUI link answers, the calls of AI clients by tool and by day, the last call, and the 50 newest calls.

| Key      | Action                                                                  |
| -------- | ----------------------------------------------------------------------- |
| `e`      | Switch the MCP server on or off.                                        |
| `t`      | Switch the moves to the Trash. Turning them on asks for a confirmation. |
| `g`      | Switch the GUI link.                                                    |
| `j`, `k` | Scroll the tab one line down or up.                                     |

## Apps

The Apps tab lists the installed apps, largest first. The UI reads the list first and then measures the sizes, which takes a few seconds the first time.

| Key     | Action                                                                                 |
| ------- | -------------------------------------------------------------------------------------- |
| `Enter` | Show the uninstall plan of the app: the app and its leftovers, with a confidence each. |
| `u`     | Move the high and medium items of the plan to the Trash, after a confirmation.         |
| `S`     | Show or hide the `system` apps.                                                        |
| `s`     | Sort by total size or by name.                                                         |

The scope says who can remove an app. A `user` app is yours. A `root` app needs an administrator or its package manager, so dclean does not move it. A `system` app is part of the OS, and dclean never removes it. When the app runs, the plan warns you to quit it first.

## Clean safely

- `d` moves the candidates to the Trash. You can restore them from there.
- Each action shows the size that it frees, and asks you to confirm.
- `D` deletes permanently. You must type `delete` and press `Enter`. `Esc` cancels.
- If a job still runs when you press `q`, the UI asks before it quits.

## Terminal support

- The UI uses the 16 basic colors of the terminal. Text, such as `[x]`, `safe`, or `failed`, always gives the meaning too.
- Set `NO_COLOR=1` to turn off all colors.
- Without a UTF-8 locale, or on the Linux console, the UI draws its boxes with ASCII characters.
- The UI draws again when you resize the terminal. Below 100 columns, the Details pane hides. Press `Enter` to open it.
- The UI replaces control characters in file names with `?`.
- The UI restores the terminal when it quits, crashes, or gets `SIGTERM` or `SIGHUP`.
- `dclean tui` needs a terminal. When its output goes to a pipe or a file, it stops with an error.
