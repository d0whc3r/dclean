---
title: CLI
description: Every command and option of the dclean CLI, from its built-in help.
sidebar:
  order: 1
---

This page lists the help text of each `dclean` command. The script `apps/docs/scripts/cli-reference.sh` writes it from the clap definitions in `crates/cli`, so do not edit it by hand. Run `make docs-cli` after you change the CLI.

## `dclean`

```text
Find and clean developer caches and build artifacts

Usage: dclean <COMMAND>

Commands:
  scan        Scan a directory: show the biggest entries and the artifacts that can be cleaned
  clean       Clean artifact folders, workspace roots, or global caches. The Trash is the default
  caches      Show the size of the global tool caches that exist on this machine
  rules       List the cleanup rules (built-in plus rules.d), also the disabled ones, or switch one
  history     Show the cleanups of the app, the CLI, and the MCP server, newest first
  analysis    Show the space freed by day, ecosystem, and project, the regrowth, the stale projects, the failing rules, and the recommendations, from the history of the cleanups
  df          Show the total, used, free, used %, and reclaimable space of the volume of a folder
  diff        Compare the newest scan of a folder with the scan before it: the total, the cleanable bytes, and the cleanable bytes of each ecosystem and project
  alerts      List the growth alert rules of config.toml, or check them against the scan history. An alert only reports growth: it never cleans
  report      Scan a folder and print a read-only storage report: the totals, the biggest entries, and the cleanable artifacts. It never cleans
  schedule    Run `dclean report` on a daily or weekly schedule with launchd (macOS) or a systemd user timer (Linux), as the current user. A schedule never cleans
  mcp         Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config
  web         Serve the dclean UI on 127.0.0.1 and open it in the browser
  tui         Open the terminal UI: the tabs of the desktop app and a jobs panel. Scans the folder first
  config      Show or change the configuration
  apps        Find installed apps and their leftovers, and move an app with its leftovers to the Trash
  duplicates  Find groups of files with the same content under the folders, and move the copies that you name to the Trash. Hard links are listed apart: they share one copy on disk
  worktrees   Scan a folder and list its linked Git worktrees with their states and evidence, and remove the finished ones with `git worktree remove`
  trash       Show the size of the Trash, and empty it
  update      Replace this binary with the CLI of the latest GitHub release, after a check of its SHA-256 sum
  help        Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version

Docs: https://d0whc3r.github.io/dclean/
```

### `dclean scan`

```text
Scan a directory: show the biggest entries and the artifacts that can be cleaned

Usage: dclean scan [OPTIONS] [PATH]

Arguments:
  [PATH]
          Folder to scan. Defaults to the first of `scan.roots` in the config, else the current folder (unless it is `/` or home), else the first likely project folder, such as ~/projects

Options:
      --at <AT>
          Show the entries of this folder inside the scan instead of the root. A relative path starts at the scanned folder

  -t, --top <TOP>
          Number of entries to show in each list

          [default: 15]

      --group-by <GROUP_BY>
          Group cleanable artifacts by project, ecosystem, or rule

          Possible values:
          - project:   Group candidates by project: the Git repository with its checkouts, else the folder of the marker, else the parent folder
          - ecosystem: Group candidates by ecosystem (rust, js, python, ...)
          - rule:      Group candidates by rule / artifact kind

      --safety <SAFETY>
          Only include candidates with these safety levels (repeatable or comma-separated)

          [possible values: safe, caution, dangerous]

      --ecosystem <ECOSYSTEM>
          Only include candidates from these ecosystems (repeatable or comma-separated)

      --min-size <MIN_SIZE>
          Only include candidates at least this large (e.g. `100M`, `1G`, `500MiB`, or bytes)

      --older-than <OLDER_THAN>
          Only include candidates untouched for at least this duration (e.g. `30d`, `24h`)

      --json
          Print JSON: the state, the entries, and the candidates (plus groups when `--group-by` is set)

      --stream
          Print the scan events as they happen, one JSON object per line: `scan_progress`, `scan_found` (a candidate preview), and a last `scan_ended`. Ctrl-C cancels the scan

      --export <FILE>
          Also write the scan to FILE as a scan export (JSON, mode 0600): the root, the time, the unreadable count and paths, and every folder and file name with its size and modification time. The UI opens it read-only

  -h, --help
          Print help (see a summary with '-h')
```

### `dclean clean`

```text
Clean artifact folders, workspace roots, or global caches. The Trash is the default

Usage: dclean clean [OPTIONS] <PATHS>...

Arguments:
  <PATHS>...


Options:
      --method <METHOD>
          Possible values:
          - trash:  Move to the Trash
          - delete: Delete permanently

          [default: trash]

      --trash
          Move matched folders to the Trash (shorthand for `--method trash`)

      --delete
          Delete matched folders permanently (shorthand for `--method delete`)

      --command
          Run the official clean command of the rule instead, for example `cargo clean`

      --prefer-command
          Prefer the rule's official clean command when available, falling back to Trash or Delete

      --ignore
          Add matched folders to `ignored` in config.toml instead of cleaning them

      --dry-run
          Show what would be cleaned or ignored without making any changes

      --format <FORMAT>
          With --dry-run, print the matched folders as text for another tool instead of the plan

          Possible values:
          - prompt: A prompt for a coding agent: it asks the agent to check each folder for Git work and to prefer the official clean command of the tool
          - paths:  One path in each line

      --group-by <GROUP_BY>
          Group matched candidates by project, ecosystem, or rule

          Possible values:
          - project:   Group candidates by project: the Git repository with its checkouts, else the folder of the marker, else the parent folder
          - ecosystem: Group candidates by ecosystem (rust, js, python, ...)
          - rule:      Group candidates by rule / artifact kind

      --safety <SAFETY>
          Only include candidates with these safety levels (repeatable or comma-separated)

          [possible values: safe, caution, dangerous]

      --ecosystem <ECOSYSTEM>
          Only include candidates from these ecosystems (repeatable or comma-separated)

      --min-size <MIN_SIZE>
          Only include candidates at least this large (e.g. `100M`, `1G`, `500MiB`, or bytes)

      --older-than <OLDER_THAN>
          Only include candidates untouched for at least this duration (e.g. `30d`, `24h`)

      --yes
          Do not ask before a permanent delete

      --jobs <N>
          Run the cleanups as jobs, at most N at once (1 to 4), and print each job as it ends. Ctrl-C cancels the queued jobs; a second Ctrl-C also stops the running clean commands

      --json
          Print JSON: per-path results, freed vs Trash totals, and remaining reclaimable bytes

  -h, --help
          Print help (see a summary with '-h')
```

### `dclean caches`

```text
Show the size of the global tool caches that exist on this machine

Usage: dclean caches [OPTIONS]

Options:
      --json
  -h, --help  Print help
```

### `dclean rules`

```text
List the cleanup rules (built-in plus rules.d), also the disabled ones, or switch one

Usage: dclean rules [OPTIONS] [COMMAND]

Commands:
  show     Show what a rule matches, what cleaning does, how to restore, its limits, its sources, and what the last scan found
  enable   Switch a rule on: remove it from `[rules] disabled` in config.toml, or add a package rule to `[rules] approved`
  disable  Switch a rule off: add it to `[rules] disabled` in config.toml, or remove a package rule from `[rules] approved`
  import   Check each [[rule]] of TOML files (or stdin), print what the import does, and save the rules to rules.d/<id>.toml. With an invalid rule it saves nothing and exits 1
  new      Draft a cache rule for a folder, edit it in $VISUAL or $EDITOR, and save it when it is valid
  clone    Copy a rule under a new id. The same id makes an override of a built-in rule
  edit     Edit a rule as TOML in $VISUAL or $EDITOR, and save it when it is valid
  test     Show what a draft rule from a TOML file (or stdin) finds now, and write nothing
  remove   Remove a custom or proposed rule, or reset an override to the built-in rule
  approve  Switch on a rule that the MCP server proposed, and move it to rules.d/<id>.toml
  export   Print rules as the TOML of one rule file, or write it to a file
  help     Print this message or the help of the given subcommand(s)

Options:
      --scan <SCAN>  Scan this folder and measure the global caches first, so the found counts are filled
      --json
  -h, --help         Print help
```

#### `dclean rules show`

```text
Show what a rule matches, what cleaning does, how to restore, its limits, its sources, and what the last scan found

Usage: dclean rules show [OPTIONS] <ID>

Arguments:
  <ID>

Options:
      --scan <SCAN>  Scan this folder and measure the tool caches first, so the details count the matches
      --json
  -h, --help         Print help
```

#### `dclean rules enable`

```text
Switch a rule on: remove it from `[rules] disabled` in config.toml, or add a package rule to `[rules] approved`

Usage: dclean rules enable <ID>

Arguments:
  <ID>

Options:
  -h, --help  Print help
```

#### `dclean rules disable`

```text
Switch a rule off: add it to `[rules] disabled` in config.toml, or remove a package rule from `[rules] approved`

Usage: dclean rules disable <ID>

Arguments:
  <ID>

Options:
  -h, --help  Print help
```

#### `dclean rules import`

```text
Check each [[rule]] of TOML files (or stdin), print what the import does, and save the rules to rules.d/<id>.toml. With an invalid rule it saves nothing and exits 1

Usage: dclean rules import [OPTIONS] [FILES]...

Arguments:
  [FILES]...  The TOML files; `-` or nothing reads stdin

Options:
      --dry-run     Print the check and save nothing
      --only-valid  Save the valid rules when other rules are invalid
      --json
  -h, --help        Print help
```

#### `dclean rules new`

```text
Draft a cache rule for a folder, edit it in $VISUAL or $EDITOR, and save it when it is valid

Usage: dclean rules new [OPTIONS] --from <FROM>

Options:
      --from <FROM>  The folder that the rule cleans
      --print        Print the draft as TOML and write nothing, as in `dclean rules new --from ~/.cache/tool --print`
  -h, --help         Print help
```

#### `dclean rules clone`

```text
Copy a rule under a new id. The same id makes an override of a built-in rule

Usage: dclean rules clone <ID> <NEW_ID>

Arguments:
  <ID>
  <NEW_ID>

Options:
  -h, --help  Print help
```

#### `dclean rules edit`

```text
Edit a rule as TOML in $VISUAL or $EDITOR, and save it when it is valid

Usage: dclean rules edit <ID>

Arguments:
  <ID>

Options:
  -h, --help  Print help
```

#### `dclean rules test`

```text
Show what a draft rule from a TOML file (or stdin) finds now, and write nothing

Usage: dclean rules test [OPTIONS] [FILE]

Arguments:
  [FILE]  The TOML file with one [[rule]]; `-` or nothing reads stdin

Options:
      --scan <SCAN>  Scan this folder first: a project rule matches only a scanned tree
      --json
  -h, --help         Print help
```

#### `dclean rules remove`

```text
Remove a custom or proposed rule, or reset an override to the built-in rule

Usage: dclean rules remove <ID>

Arguments:
  <ID>

Options:
  -h, --help  Print help
```

#### `dclean rules approve`

```text
Switch on a rule that the MCP server proposed, and move it to rules.d/<id>.toml

Usage: dclean rules approve <ID>

Arguments:
  <ID>

Options:
  -h, --help  Print help
```

#### `dclean rules export`

```text
Print rules as the TOML of one rule file, or write it to a file

Usage: dclean rules export [OPTIONS] <IDS>...

Arguments:
  <IDS>...

Options:
      --output <OUTPUT>  Write the TOML to this file
      --json
  -h, --help             Print help
```

### `dclean history`

```text
Show the cleanups of the app, the CLI, and the MCP server, newest first

Usage: dclean history [OPTIONS]

Options:
      --since <SINCE>    Only the cleanups of this last period: a number and a unit, `s`, `m`, `h`, or `d`, for example `30d`
      --method <METHOD>  [possible values: trash, delete, command]
      --ok <OK>          Only the cleanups that worked (`true`) or failed (`false`) [possible values: true, false]
      --limit <LIMIT>    Show at most this many cleanups
      --json
  -h, --help             Print help
```

### `dclean analysis`

```text
Show the space freed by day, ecosystem, and project, the regrowth, the stale projects, the failing rules, and the recommendations, from the history of the cleanups

Usage: dclean analysis [OPTIONS]

Options:
      --since <SINCE>          Only the cleanups of this last period: a number and a unit, `s`, `m`, `h`, or `d`, for example `30d`
      --ecosystem <ECOSYSTEM>  Only the cleanups of this ecosystem, for example `js`
      --rule <RULE>            Only the cleanups of this rule id
      --project <PROJECT>      Only the projects whose folder contains this text
      --json
  -h, --help                   Print help
```

### `dclean df`

```text
Show the total, used, free, used %, and reclaimable space of the volume of a folder

Usage: dclean df [OPTIONS] [PATH]

Arguments:
  [PATH]  Defaults to the start folder of `dclean scan`

Options:
      --json  Print JSON
  -h, --help  Print help
```

### `dclean diff`

```text
Compare the newest scan of a folder with the scan before it: the total, the cleanable bytes, and the cleanable bytes of each ecosystem and project

Usage: dclean diff [OPTIONS] [PATH]

Arguments:
  [PATH]  Defaults to the start folder of `dclean scan`

Options:
      --json  Print JSON
  -h, --help  Print help
```

### `dclean alerts`

```text
List the growth alert rules of config.toml, or check them against the scan history. An alert only reports growth: it never cleans

Usage: dclean alerts <COMMAND>

Commands:
  list   List the alert rules of config.toml
  check  Compare the newest scan of a folder with the newest earlier scan under the same rules, and show each rule whose growth reached its threshold. Exits 0 also when one fires
  help   Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean alerts list`

```text
List the alert rules of config.toml

Usage: dclean alerts list [OPTIONS]

Options:
      --json
  -h, --help  Print help
```

#### `dclean alerts check`

```text
Compare the newest scan of a folder with the newest earlier scan under the same rules, and show each rule whose growth reached its threshold. Exits 0 also when one fires

Usage: dclean alerts check [OPTIONS] [PATH]

Arguments:
  [PATH]  Defaults to the start folder of `dclean scan`

Options:
      --json
  -h, --help  Print help
```

### `dclean report`

```text
Scan a folder and print a read-only storage report: the totals, the biggest entries, and the cleanable artifacts. It never cleans

Usage: dclean report [OPTIONS] [ROOT]

Arguments:
  [ROOT]  Folder to scan. Defaults to the start folder of `dclean scan`

Options:
      --json           Print the report as JSON
      --output <FILE>  Write the report to this file (mode 0600) instead of stdout
  -h, --help           Print help
```

### `dclean schedule`

```text
Run `dclean report` on a daily or weekly schedule with launchd (macOS) or a systemd user timer (Linux), as the current user. A schedule never cleans

Usage: dclean schedule <COMMAND>

Commands:
  add     Add a schedule and register it with launchd (macOS) or a systemd user timer (Linux)
  list    List the schedules with the health of each one and its last run
  pause   Stop the runs of a schedule and keep its files
  resume  Start the runs of a paused schedule again
  remove  Unregister a schedule and delete its unit, spec, status, lock, and report
  run     Scan now, write the report, and record the status. The scheduler runs this command
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean schedule add`

```text
Add a schedule and register it with launchd (macOS) or a systemd user timer (Linux)

Usage: dclean schedule add [OPTIONS] --every <EVERY> <NAME> [ROOT]

Arguments:
  <NAME>
  [ROOT]  Folder to scan. Defaults to the start folder of `dclean scan`

Options:
      --every <EVERY>  [possible values: daily, weekly]
      --at <AT>        Local time of the run, HH:MM. A weekly report runs on Monday [default: 09:00]
  -h, --help           Print help
```

#### `dclean schedule list`

```text
List the schedules with the health of each one and its last run

Usage: dclean schedule list [OPTIONS]

Options:
      --json
  -h, --help  Print help
```

#### `dclean schedule pause`

```text
Stop the runs of a schedule and keep its files

Usage: dclean schedule pause <NAME>

Arguments:
  <NAME>

Options:
  -h, --help  Print help
```

#### `dclean schedule resume`

```text
Start the runs of a paused schedule again

Usage: dclean schedule resume <NAME>

Arguments:
  <NAME>

Options:
  -h, --help  Print help
```

#### `dclean schedule remove`

```text
Unregister a schedule and delete its unit, spec, status, lock, and report

Usage: dclean schedule remove <NAME>

Arguments:
  <NAME>

Options:
  -h, --help  Print help
```

#### `dclean schedule run`

```text
Scan now, write the report, and record the status. The scheduler runs this command

Usage: dclean schedule run <NAME>

Arguments:
  <NAME>

Options:
  -h, --help  Print help
```

### `dclean mcp`

```text
Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config

Usage: dclean mcp [COMMAND]

Commands:
  setup  Show how to add dclean to an MCP client: its CLI command, or its config file and the snippet to add. Without a client, list the clients and what dclean finds in their config files
  help   Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean mcp setup`

```text
Show how to add dclean to an MCP client: its CLI command, or its config file and the snippet to add. Without a client, list the clients and what dclean finds in their config files

Usage: dclean mcp setup [OPTIONS] [CLIENT]

Arguments:
  [CLIENT]  The id of the client, for example `cursor`

Options:
      --write  Add dclean to the config file of the client: show the diff, ask, and write after a backup to `<file>.dclean-backup`. Only for a client without a CLI command
      --yes    Do not ask before the write
  -h, --help   Print help
```

### `dclean web`

```text
Serve the dclean UI on 127.0.0.1 and open it in the browser

Usage: dclean web [OPTIONS]

Options:
      --port <PORT>  Port to listen on. 0 lets the system pick a free port [default: 0]
      --no-open      Print the URL but do not open the browser
  -h, --help         Print help
```

### `dclean tui`

```text
Open the terminal UI: the tabs of the desktop app and a jobs panel. Scans the folder first

Usage: dclean tui [OPTIONS] [PATH]

Arguments:
  [PATH]  Folder to scan. Defaults to the start folder of `dclean scan`

Options:
      --no-mouse  Do not capture the mouse, so the terminal can select text
  -h, --help      Print help
```

### `dclean config`

```text
Show or change the configuration

Usage: dclean config <COMMAND>

Commands:
  path     Print the config directory
  init     Create config.toml with comments and an empty rules.d folder, if they do not exist
  show     Print the effective configuration
  protect  Add a folder to `protected`: dclean never proposes it or anything inside it
  ignore   Add a folder to `ignored`: dclean never proposes this exact folder
  help     Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean config path`

```text
Print the config directory

Usage: dclean config path

Options:
  -h, --help  Print help
```

#### `dclean config init`

```text
Create config.toml with comments and an empty rules.d folder, if they do not exist

Usage: dclean config init

Options:
  -h, --help  Print help
```

#### `dclean config show`

```text
Print the effective configuration

Usage: dclean config show

Options:
  -h, --help  Print help
```

#### `dclean config protect`

```text
Add a folder to `protected`: dclean never proposes it or anything inside it

Usage: dclean config protect <PATH>

Arguments:
  <PATH>

Options:
  -h, --help  Print help
```

#### `dclean config ignore`

```text
Add a folder to `ignored`: dclean never proposes this exact folder

Usage: dclean config ignore <PATH>

Arguments:
  <PATH>

Options:
  -h, --help  Print help
```

### `dclean apps`

```text
Find installed apps and their leftovers, and move an app with its leftovers to the Trash

Usage: dclean apps <COMMAND>

Commands:
  list    List the installed apps (macOS bundles, Linux desktop entries, flatpaks, and snaps) with their size, the size of their leftovers, and their scope. The first run measures every app
  show    Show the uninstall plan of an app: the app and its leftovers, with sizes and confidence
  remove  Move an app and its high and medium confidence leftovers to the Trash. Prints the plan first and asks before it moves anything. A Trash move frees no space until the Trash is emptied
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean apps list`

```text
List the installed apps (macOS bundles, Linux desktop entries, flatpaks, and snaps) with their size, the size of their leftovers, and their scope. The first run measures every app

Usage: dclean apps list [OPTIONS]

Options:
      --scope <SCOPE>
          Only the apps of this scope. `system` apps are part of the OS

          [possible values: user, root, system]

      --kind <KIND>
          Only the apps of this kind

          [possible values: bundle, desktop, flatpak, snap, brew, deb, rpm, pacman, appimage, registry]

      --min-size <MIN_SIZE>
          Only the apps whose total size is at least this, such as 500M or 2G

      --include-system
          Also list the `system` apps, which are hidden by default

      --sort <SORT>
          Possible values:
          - name: By name
          - size: By total size, largest first

          [default: name]

      --json


  -h, --help
          Print help (see a summary with '-h')
```

#### `dclean apps show`

```text
Show the uninstall plan of an app: the app and its leftovers, with sizes and confidence

Usage: dclean apps show [OPTIONS] <ID>

Arguments:
  <ID>  The id of the app, as `dclean apps list` prints it

Options:
      --json
  -h, --help  Print help
```

#### `dclean apps remove`

```text
Move an app and its high and medium confidence leftovers to the Trash. Prints the plan first and asks before it moves anything. A Trash move frees no space until the Trash is emptied

Usage: dclean apps remove [OPTIONS] <ID>

Arguments:
  <ID>  The id of the app, as `dclean apps list` prints it

Options:
      --low   Also move the low confidence leftovers
      --yes   Do not ask before the move
      --json  Print the plan and the results as JSON
  -h, --help  Print help
```

### `dclean duplicates`

```text
Find groups of files with the same content under the folders, and move the copies that you name to the Trash. Hard links are listed apart: they share one copy on disk

Usage: dclean duplicates [OPTIONS] [PATHS]...

Arguments:
  [PATHS]...  Folders to read. Defaults to the start folder of `dclean scan`

Options:
      --reference <PATH>     A folder to read whose copies are references: `--trash` never moves one. Repeat it for more folders
      --min-size <MIN_SIZE>  Only the files of at least this size, such as 100K or 1G [default: 1M]
      --trash <PATH>         Move this member of a group to the Trash. Repeat it for more files. Each group keeps at least one copy
      --yes                  Do not ask before the move
      --json
  -h, --help                 Print help
```

### `dclean worktrees`

```text
Scan a folder and list its linked Git worktrees with their states and evidence, and remove the finished ones with `git worktree remove`

Usage: dclean worktrees [OPTIONS] [PATH]

Arguments:
  [PATH]  Folder to scan. Defaults to the start folder of `dclean scan`

Options:
      --check-prs      Read the GitHub pull request of each pushed worktree with `gh` (network). A scan never does
      --remove <PATH>  Remove this worktree with `git worktree remove`. It must be Integrated or PR merged. Repeat it for more worktrees
      --delete-branch  With `--remove`, also delete the local branch with `git branch -d`, which keeps a branch that is not merged
      --yes            Do not ask before the removal
      --json
  -h, --help           Print help
```

### `dclean trash`

```text
Show the size of the Trash, and empty it

Usage: dclean trash <COMMAND>

Commands:
  status  Show the size and the item count of the Trash, and whether dclean can read it
  empty   Empty the Trash: delete its items for good. Asks before it deletes
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

#### `dclean trash status`

```text
Show the size and the item count of the Trash, and whether dclean can read it

Usage: dclean trash status [OPTIONS]

Options:
      --json
  -h, --help  Print help
```

#### `dclean trash empty`

```text
Empty the Trash: delete its items for good. Asks before it deletes

Usage: dclean trash empty [OPTIONS]

Options:
      --yes      Do not ask before the delete
      --dry-run  Show what would be deleted, and delete nothing
      --json
  -h, --help     Print help
```

### `dclean update`

```text
Replace this binary with the CLI of the latest GitHub release, after a check of its SHA-256 sum

Usage: dclean update [OPTIONS]

Options:
      --check  Only print the current and the latest version. Install nothing
  -h, --help   Print help
```
