---
title: Use the desktop app
description: Scan, explore, and clean with the dclean desktop app.
sidebar:
  order: 2
---

The desktop app is a Tauri app with the dclean UI. The [web UI](/dclean/guides/web-ui/) is the same UI in a browser.

![The Overview tab, with the total size, the cleanable size, and the space for each ecosystem](../../../assets/screenshots/overview-dark.png)

![The Explorer tab, with the folder tree, the treemap, and the findings of each folder](../../../assets/screenshots/explorer-dark.png)

## Update the app

Choose **dclean → Check for Updates…** on macOS or **Help → Check for Updates…** on Windows and Linux. If macOS runs a read-only copy, [move dclean to Applications](/dclean/guides/updates/#the-desktop-app).

At start, the app checks the latest GitHub release. When a newer version exists, the app downloads and installs it in the background, and then a toast shows **dclean X is ready.** with **Restart**. **Restart** starts the new version. The update is signed, and the app refuses an update whose signature does not match. The macOS app, the AppImage, and the Windows app update this way. To switch the check off, set [`[update] auto = false`](/dclean/reference/config/#update).

## Start a scan

Start a scan from the top bar with **Rescan**. Without a folder, the app scans [the start folder](/dclean/reference/config/#scan). The progress shows the number of entries, the bytes, and the current folder. You can cancel a scan.

On Linux, the AppImage offers dclean in **Open with** for a folder in the file manager. dclean then opens and scans that folder. A path that is missing or that is not a folder shows an error, and no scan starts. A second **Open with** while dclean is open starts a second dclean app. The file manager shows the AppImage only when a desktop integration tool, such as [Gear Lever](https://github.com/mijorus/gearlever), installs its desktop entry. If folders then open in dclean, set your file manager again with `xdg-mime default <file-manager>.desktop inode/directory`.

## Pick the theme

The UI follows the light or dark theme of the system. To pick another theme, use the switch in the top bar: **System**, **Light**, or **Dark**. The UI keeps the choice after a restart.

## The tabs

| Tab | What it shows |
| --- | --- |
| Overview | The total size, the cleanable size, the space per ecosystem, the largest folders, and the stale experiments: folders named `tries`, `experiments`, or `worktrees` with no write for 30 days, as a report with no clean action. |
| Explorer | The folder tree of the scan, largest first, with a treemap, the findings of each folder, and a details panel. |
| Cleanup | The cleanable artifacts of the scan, with filters and an inspector. |
| Tool caches | The global caches of your tools that exist on this machine. |
| Apps | The installed apps with their size, leftovers, total, scope, and kind, and the uninstall plan of each app: the app and its leftovers. System apps are hidden until you select **System (protected)** in the Scope filter, and dclean never removes them. |
| Duplicates | The groups of files with the same content, so that you can move copies to the Trash. |
| Analysis | The space freed by day, ecosystem, and project, the regrowth, the stale projects, the failing rules, and the recommendations, from the history of the cleanups. |
| Protected | The protected and ignored paths. Read [Protect and ignore folders](/dclean/guides/protect-and-ignore/). |
| Rules | The built-in rules and your rules, with what each rule found. You can switch a rule on or off. |
| History | The cleanups of the app, the CLI, and the MCP server, kept between runs. |
| MCP | The MCP settings, the setup command, the calls of AI clients by tool and by day, and the recent calls. Read [Use dclean from an AI client](/dclean/guides/mcp/). |

## Clean a folder

1. Open the **Cleanup** tab or the **Tool caches** tab.
2. Filter the list by text, safety level, ecosystem, or minimum size.
3. Select one or more folders. The inspector shows what the folder is, how safe it is, and how it comes back.
4. Choose an action:
   - **Move to Trash** moves the folders to the Trash. This is the default.
   - **Run** runs the official clean command of the rule, for example `cargo clean`, and shows its output.
   - **Delete permanently** removes the folders after a confirmation. You cannot undo it.

## Uninstall an app

1. Open the **Apps** tab and click an app. The plan lists the app and its leftovers, each with a size and a match level.
2. Check the selection. dclean selects the high matches first. Check a medium or low match before you select it. An item that needs an administrator cannot be selected.
3. Click **Uninstall** and confirm. dclean moves each selected item to the Trash. The space comes back when you empty the Trash.

The Explorer opens the plan of an app bundle with **Plan uninstall in Apps** in its menu.

## Act from the Explorer

Each row of the Explorer shows the cleanable space of the folder, the number of findings in it, their rules, and the least safe level. The details panel shows the size, the findings, and the actions of the current row.

Each treemap tile takes the color of its ecosystem, and a hatch covers the share of the tile that you can clean. **Tile area** sets the area of a tile by its size or by its file count. **Color tiles by** sets the color by the ecosystem or by the last write in the folder, from the last 7 days to older than 12 months.

- Open the menu of a row or a treemap tile with a right click or the row button. It holds the actions that apply to the entry: **Move to Trash**, **Run** the clean command, **Protect**, **Ignore**, and **Show in Cleanup** for a folder with findings, and **Open in Explorer**, **Reveal in file manager**, **Copy path**, **New rule from this folder**, **Find duplicates here**, and **Scan only this folder** for any folder.
- Select rows with their checkbox. The selection bar of Cleanup cleans, protects, or ignores their findings, and a permanent delete asks first. A guarded finding stays out of the selection.

A read-only scan export turns all of these actions off.

## Keep a folder out of the list

The inspector has two more actions:

- **Ignore this folder** removes this one folder from the list.
- **Protect** a project removes the project folder and everything in it from every list.

Read [Protect and ignore folders](/dclean/guides/protect-and-ignore/).
