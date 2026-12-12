---
title: Terminal UI keys
description: Every key of dclean tui, for all tabs and for each tab.
sidebar:
  order: 7
---

This page lists every key of `dclean tui`. Press `?` in the terminal UI to see a short list. The help screen also names this documentation site. Read [Use the terminal UI](/dclean/guides/tui/) for the tabs and the safety rules.

## All tabs

| Key | Action |
| --- | --- |
| `1` to `9` | Open a tab: Overview, Explorer, Cleanup, Caches, Rules, History, Apps, MCP, or Worktrees. |
| `Tab`, `Shift+Tab` | Open the next or the previous tab. |
| `j`, `Down` | Move the selection down. |
| `k`, `Up` | Move the selection up. |
| `Enter`, `l`, `Right` | Open a folder, the details, an app plan, or an Overview row. On a group row of Cleanup, fold or unfold the group. |
| `h`, `Left`, `Backspace` | Go back to the parent folder in the Explorer. In a grouped Cleanup list, fold the group. |
| `/` | Filter the list. `eco:js` keeps one ecosystem. The Overview has no filter. |
| `s` | Sort by size or by name. |
| `r` | Scan the folder again. |
| `v` | List the mounted volumes, with their free space. `j` and `k` move, `Enter` scans the selected volume, and `Esc` closes the list. |
| `J` | Move to the Jobs panel, or back to the list. |
| `c` | In the Jobs panel, cancel the selected job. |
| `U` | Check for and install an update. Press again to restart when the footer says it is ready. |
| `?` | Show the keys. Any key closes the list. |
| `Esc` | Close the details, leave the Jobs panel, clear the filter, or stop a scan. |
| `q`, `Ctrl+C` | Quit. If a job still runs, the UI asks first. |
| Mouse | Click a tab or a row, and scroll the list. `--no-mouse` turns the mouse off. |

## Cleanup and Caches

These keys act on the marked candidates. When no candidate is marked, `d`, `D`, `x`, `X`, `i`, `p`, `y`, and `Y` act on the selected candidate.

| Key | Action |
| --- | --- |
| `space` | Mark or unmark a candidate. On a group row, mark or unmark the group. |
| `a` | Mark all the visible candidates, or none. |
| `S` | Mark the visible `safe` candidates, or unmark them. |
| `T` | Mark the visible candidates that did not change for 30 days or more, or unmark them. |
| `d` | Move to the Trash. |
| `D` | Delete permanently. Type `delete` and press `Enter` to confirm. |
| `x` | Run the clean command of the rule. |
| `X` | Run the clean command where the rule has one, else move to the Trash. |
| `i` | Ignore the folders: add them to `ignored`. |
| `p` | Protect the folders: add them to `protected`. |
| `y` | Copy a prompt for a coding agent: it asks the agent to check each folder for Git work and to prefer the official clean command. |
| `Y` | Copy the paths, one in each line. |
| `g` | In Cleanup, group by project, ecosystem, or rule, or show a flat list. |
| `e` | In a grouped Cleanup list, fold or unfold all the groups. |
| `E` | Empty the Trash, after a confirmation. This key works in all tabs. |

`y` and `Y` send the text to the clipboard with an OSC 52 escape sequence. Some terminals ignore OSC 52, so dclean also writes the text to `selection-prompt.txt` or `selection-paths.txt` in the config folder, and the status line shows the path. A text larger than 74,994 bytes goes only to the file, because many terminals refuse a longer OSC 52 sequence. A path whose name is not valid UTF-8 or holds a control character is left out, and the status line says how many.

A bulk mark (`a`, `S`, or `T`) skips a report-only candidate and a candidate whose guard is not clear.

## Explorer

| Key | Action                                                                            |
| --- | --------------------------------------------------------------------------------- |
| `n` | Make a draft rule from the selected folder and open it in `$VISUAL` or `$EDITOR`. |

## Rules

| Key | Action |
| --- | --- |
| `space` | Switch the selected rule on or off. |
| `Enter` | Show the details of the rule. |
| `o` | Filter by origin: builtin, override, custom, proposed, package, external, then all. |
| `t` | Test the rule: show what it finds now. |
| `e` | Edit the rule in `$VISUAL` or `$EDITOR`. A proposed rule needs `A` or `D` first. |
| `C` | Clone the rule under the id `<id>-copy`, in the editor. |
| `A` | Approve a proposed rule. |
| `D` | Delete a custom rule, reset an override, or discard a proposed rule, after a confirmation. A built-in rule cannot go: switch it off with `space`. |

## Apps

| Key | Action |
| --- | --- |
| `Enter` | Show the uninstall plan of the app. |
| `u` | Move the high and medium confidence items of the plan to the Trash, after a confirmation. |
| `S` | Show or hide the `system` apps. |
| `s` | Sort by total size or by name. |

## MCP

| Key      | Action                                                                  |
| -------- | ----------------------------------------------------------------------- |
| `e`      | Switch the MCP server on or off.                                        |
| `t`      | Switch the moves to the Trash. Turning them on asks for a confirmation. |
| `g`      | Switch the GUI link.                                                    |
| `j`, `k` | Scroll the tab one line down or up.                                     |

## Worktrees

| Key     | Action                                            |
| ------- | ------------------------------------------------- |
| `P`     | Read the pull request of each worktree with `gh`. |
| `Enter` | Show the state and the evidence of the worktree.  |

## Filter and confirmation

While you type a filter or a confirmation, the keys go to the text.

| Key           | Action                       |
| ------------- | ---------------------------- |
| Any character | Add it to the text.          |
| `Backspace`   | Erase the last character.    |
| `Enter`       | Keep the filter, or confirm. |
| `Esc`         | Clear the filter, or cancel. |
