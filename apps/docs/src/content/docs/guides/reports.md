---
title: Scheduled reports
description: Get a read-only storage report on a daily or weekly schedule, and see when a run is missed or fails.
sidebar:
  order: 9
---

A storage report is a read-only summary of one scan: the totals, the 10 biggest entries, and the 10 biggest cleanable artifacts. `dclean report` writes one now, and `dclean schedule` writes one every day or every week. A report and a schedule never clean anything.

## Write a report now

```sh
dclean report ~/projects
dclean report ~/projects --json
dclean report ~/projects --json --output ~/reports/projects.json
```

With `--output`, dclean writes the file with mode 0600 and prints nothing. The "Storage reports" section of the [App API page](/dclean/reference/api/) describes each field of the JSON document.

## Add a schedule

```sh
dclean schedule add projects ~/projects --every daily --at 09:00
dclean schedule add home ~ --every weekly
```

- A name has 1 to 32 characters: `a` to `z`, `0` to `9`, and `-`. It starts with a letter or a digit.
- `--at` is the local time of the run. The default is 09:00. A weekly schedule runs on Monday.
- On macOS, dclean writes `~/Library/LaunchAgents/dev.d0whc3r.dclean.report.NAME.plist` and loads it with `launchctl bootstrap`. On Linux, it writes the systemd user units `dclean-report-NAME.service` and `dclean-report-NAME.timer` in `~/.config/systemd/user` and enables the timer.
- The unit runs only `dclean schedule run NAME` as your user, with a low priority. dclean refuses to add or run a schedule as root.

A Mac that sleeps at the time of a run does the run when it wakes up. On Linux, `Persistent=true` also does a run that the computer missed while it was off. Any other run that does not happen shows as `missed` in `dclean schedule list`.

## Control the schedules

```sh
dclean schedule list
dclean schedule pause projects
dclean schedule resume projects
dclean schedule run projects
dclean schedule remove projects
```

`pause` unloads the unit and keeps the files. `run` writes a report now. `remove` unloads the unit and deletes it, with the spec, the status, the lock, and the report of the schedule.

## Where the status and the reports are

The files are in the config folder, `~/.config/dclean` or `$XDG_CONFIG_HOME/dclean`. Only your user can read them.

- `schedules/NAME.toml`: the spec of the schedule: the root, `every`, `at`, `paused`, and `created_at`. dclean refuses a spec with an unknown field.
- `schedules/NAME.status.json`: the last run: `started_at`, `ended_at`, `exit_code`, `error`, and `partial`.
- `schedules/NAME.lock`: a run holds this lock. A second run of the same schedule fails with "a run of NAME is still running" and changes nothing.
- `reports/NAME.json`: the newest report. dclean replaces it with each run and keeps no older report.

## See a missed or failed run

`dclean schedule list` shows the health of each schedule. `dclean schedule list --json` gives the same data with the status of the last run.

| Health | What it means |
| --- | --- |
| `ok` | The last run worked. |
| `partial` | The last run worked, but some folders could not be read, so the totals are low. |
| `failed` | The last run failed. `error` in the status tells why, for example a report file that could not be written. |
| `missed` | No run started in the period plus one hour, for example because the scheduler did not run it. |
| `interrupted` | The last run stopped before it ended, for example because the computer shut down. |
| `running` | A run is in progress. |
| `never` | The schedule has not run yet. |
| `paused` | The schedule is paused. |

## What a report omits

A report redacts the fields that can tell more than the sizes:

- It counts the unreadable entries but does not name them.
- It names the biggest entries of the root only, and gives each artifact path relative to the root.
- It has no clean command, documentation link, or project path, no environment variable, and no file content.
- The root is `~` or starts with `~/` when it is in your home folder.

## Full Disk Access on macOS

A launchd agent does not get the Full Disk Access of your terminal. On macOS, a scheduled scan cannot read the folders that macOS protects, such as `~/Library/Mail` or `~/Desktop` in some setups, and the report is `partial`. To include them, give Full Disk Access to the `dclean` binary in System Settings > Privacy & Security > Full Disk Access.
