---
title: Use the terminal UI
description: Find and clean caches in your terminal with dclean tui.
sidebar:
  order: 3
---

`dclean tui` opens the dclean UI in your terminal. It has the tabs of the [desktop app](/dclean/guides/desktop/) and a jobs panel. Use it over SSH or on a machine without a desktop.

## Start the terminal UI

```sh
dclean tui
dclean tui ~/projects
```

The UI scans the folder first. Without a folder, it scans [the start folder](/dclean/reference/config/#scan). Press `q` to quit.

## Options

| Option       | Effect                                                         |
| ------------ | -------------------------------------------------------------- |
| `PATH`       | Scan this folder instead of the start folder.                  |
| `--no-mouse` | Do not capture the mouse, so that you can select text with it. |

## Tabs

| Key | Tab      | What it shows                                                                |
| --- | -------- | ---------------------------------------------------------------------------- |
| `1` | Overview | The totals, the disk, the space freed, the ecosystems, and the advice.       |
| `2` | Explorer | The folders of the scan, largest first, with a size bar for each folder.     |
| `3` | Cleanup  | The build artifacts that you can clean.                                      |
| `4` | Caches   | The global caches of your tools. The UI measures them when you open the tab. |
| `5` | Rules    | The cleanup rules. Press `space` to switch a rule on or off.                 |
| `6` | History  | The cleanups of the app, the CLI, and the MCP server, newest first.          |
| `7` | Apps     | The installed apps with their size, leftovers, total, scope, and kind.       |
| `8` | MCP      | The MCP settings, the calls of AI clients by tool and day, and recent calls. |

In the Overview, `j` and `k` select an ecosystem or a recommendation. `Enter` opens Cleanup filtered to the ecosystem or to the project, or Rules filtered to the failing rule.

The Jobs panel shows each cleanup while it runs. Press `J` to move to the panel, and press `c` to cancel the selected job.

## Keys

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
| `/`              | Filter the list. `eco:js` keeps one ecosystem.    |
| `s`              | Sort by size or by name.                          |
| `r`              | Scan again.                                       |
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
