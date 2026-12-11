---
title: Uninstall apps
description: List the installed apps with their leftovers, and move an app and its leftovers to the Trash.
sidebar:
  order: 13
---

The **Apps** tab and `dclean apps` list the installed apps with their size and the size of their leftovers. An uninstall moves an app and the leftovers that you select to the Trash.

![The Apps tab, with the installed apps, their leftovers, and their scope](../../../assets/screenshots/apps-dark.png)

dclean reads macOS app bundles, Linux desktop entries, flatpaks, snaps, Homebrew casks, Debian, RPM, and Pacman packages, and AppImages. It reads the package databases without root and never runs a package manager to change anything. The first run measures every app, which takes a few seconds.

## Scopes

The scope says who can remove an app.

| Scope | Meaning |
| --- | --- |
| User | You can move it to the Trash. |
| Admin | It needs an administrator, root, or its package manager. dclean does not move it. |
| System (protected) | It is part of the OS, for example under `/System` or protected by SIP on macOS. dclean never removes it. |

The list hides the system apps by default. Select **System (protected)** in the Scope filter to show them. Filter also by **Kind** and minimum size.

## The uninstall plan

Click an app to open its uninstall plan. The plan is a dry run: it lists the app and its leftovers, each with its size and a confidence, and it changes nothing.

| Confidence | How the leftover matches                                                 |
| ---------- | ------------------------------------------------------------------------ |
| High       | The name is the bundle id or the package, or the item is the app itself. |
| Medium     | The name is the app name.                                                |
| Low        | The name holds the app name with other words.                            |

dclean selects the high items first. Check a medium or low item before you select it. An item that needs an administrator cannot be selected. When the app runs, the plan tells you to quit it first.

Click **Uninstall** and confirm. dclean moves each selected item to the Trash, one job for each item. Before each move, it checks that the item did not change since the plan. The space comes back when you empty the Trash.

The Explorer opens the plan of an app bundle with **Plan uninstall in Apps** in its menu.

## Leftovers of removed apps

On macOS, **Find leftovers** in the Apps tab lists the cache folders named after an app that is no longer installed, for example an app that you removed without dclean. dclean only reads them. Use **Show in folder** to check a folder, and remove it yourself.

## In the terminal

```sh
dclean apps list --sort size
dclean apps list --scope user --min-size 500M
dclean apps show com.example.Editor
dclean apps remove com.example.Editor
```

- `dclean apps list` lists the apps with their sizes and scope. Filter with `--scope` (`user`, `root`, or `system`), `--kind`, and `--min-size`. Add `--include-system` to show the system apps.
- `dclean apps show <id>` prints the uninstall plan.
- `dclean apps remove <id>` prints the plan, asks, and moves the app with its high and medium confidence leftovers to the Trash. Add `--low` to also move the low confidence leftovers, and `--yes` to skip the question.

In `dclean tui`, the Apps tab has the same list. Press `Enter` to open the plan and `u` to uninstall. Read [the keys of the terminal UI](/dclean/reference/tui-keys/#apps).
