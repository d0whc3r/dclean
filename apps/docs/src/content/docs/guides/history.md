---
title: Review the history
description: See each cleanup in the History tab, and the space freed and what comes back in the Analysis tab.
sidebar:
  order: 11
---

dclean records each cleanup of the app, the CLI, and the MCP server in `history.db` in the config folder. The **History** tab lists the cleanups. The **Analysis** tab shows what the cleanups freed and what the scans found. `dclean history` and `dclean analysis` print the same data in the terminal.

## The History tab

![The History tab, with each cleanup and the space it freed](../../../assets/screenshots/history-dark.png)

The History tab lists the cleanups, newest first. Each row shows when, the path, the action, the safety level, and the space freed. Filter the list by path or action. A link from another tab, such as **Show the failed cleanups** in Analysis, shows only the matching cleanups. Clear that filter to see every cleanup again.

The action is **Moved to Trash**, **Deleted**, or **Ran the clean command**. A move to the Trash frees space only when you empty the Trash.

## The Analysis tab

![The Analysis tab, with the space freed by day and the projects that grew again](../../../assets/screenshots/analysis-dark.png)

The Analysis tab starts with a summary, and then answers one question in each panel:

- **Where is the space?** The cleanable space of the last scan.
- **What changed since the previous scan?** The change of the cleanable space for each project or ecosystem.
- **How much space did cleaning free?** The running total of the space freed, by method.
- **What comes back after a clean?** The projects that grew again after a cleanup.
- **Which projects nobody works on?** The projects with artifacts and no change for 30 days or more.
- **What failed?** The rules whose cleanups failed, with the last error.

Each chart has **Show data**, a table with the exact numbers. Filter by project folder, dates (**From** and **To**), **Action**, **Ecosystem**, **Rule**, and **Result**. The filters apply to every chart. The dates, the action, and the result apply to the history only.

A link in a panel opens the matching candidates in Cleanup, the cache in Tool caches, the rule in Rules, or the failed cleanups in History.

## In the terminal

```sh
dclean history
dclean history --since 30d --ok false
dclean analysis --since 30d --ecosystem js
dclean diff ~/projects
```

`dclean history` prints one line for each cleanup: the time, the method, the freed size, the result, the safety level, and the path. Filter with `--since`, `--method` (`trash`, `delete`, or `command`), `--ok`, and `--limit`.

`dclean analysis` prints the space freed by day, ecosystem, and project, the regrowth, the stale projects, the stale experiments, the failing rules, and the recommendations. A stale experiment is a folder named `tries`, `experiments`, or `worktrees` with no write for 30 days. dclean only reports it and gives no clean action, because the match is by name only. Filter with `--since`, `--ecosystem`, `--rule`, and `--project`.

`dclean diff` compares the newest scan of a folder with the scan before it, the same comparison as **What changed since the previous scan?**.

Add `--json` to each command for output that a script can read. Read [Use dclean from launchers and scripts](/dclean/guides/integrations/).
