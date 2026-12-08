# dclean app API

The React UI (`apps/desktop`) talks to the Rust core through one set of operations. The same operations exist on two transports:

- **Desktop (Tauri):** a Tauri command per operation, called with `invoke`, and Tauri events for pushes.
- **Web (`dclean web`):** an HTTP route per operation on a local server, and Server-Sent Events for pushes.

The logic of each operation lives once, in the crate `dclean-app` (`crates/app`). The CLI (`crates/cli`) and the MCP server (`crates/mcp`) call the same `App`, with an emitter that does nothing. They also use operations that have no command because the UI does not need them: `App::scan` (a scan on the calling thread), `App::entry_at` (the entry of a path in the last scan), `App::candidate_holding`, `App::add_candidate` (the candidate of one path without a scan, for `dclean clean`), `App::wait_jobs` (blocks until jobs end and calls back as each one ends), `App::set_job_limit` (fewer than 4 jobs at once, for `dclean clean --jobs`), and `disk_usage_of` (the volume of any path, for `dclean df`). The Tauri commands (`apps/desktop/src-tauri`) and the axum routes (`crates/server`) are thin wrappers that call it. The TypeScript types come from the Rust types through `specta`, in `packages/api/src/bindings.ts` (generated, never edited by hand). The UI uses the client in `packages/api/src/client.ts`, which picks the transport at run time (`'__TAURI_INTERNALS__' in window`).

## Contents

- [Operations](#operations)
  - [Rule validation](#rule-validation)
- [History store](#history-store)
  - [Scan comparison](#scan-comparison)
  - [Growth alerts](#growth-alerts)
- [Events](#events)
- [Types](#types)
- [HTTP transport](#http-transport)
- [MCP link](#mcp-link)
- [JSON documents](#json-documents)
  - [Storage reports](#storage-reports)
- [Exit codes](#exit-codes)
- [Errors](#errors)

## Operations

The command name is snake_case; the HTTP route is `POST /api/<command>` with the arguments as a JSON object, and the response is the JSON of the result.

| Command | Arguments | Result | What it does |
| --- | --- | --- | --- |
| `get_state` | none | `AppState` | The current root, the scan status, and the summary of the last scan. |
| `start_scan` | `{ root: string \| null }` | `null` | Starts a scan in the background (the config root when `null`). A running scan is cancelled. Progress comes as events. |
| `cancel_scan` | none | `null` | Stops the running scan. |
| `list_children` | `{ node: number }` | `TreeEntry[]` | The children of a node of the last scan, largest first. Node 0 is the root. |
| `node_path` | `{ node: number }` | `PathCrumb[]` | The crumbs from the root to the node. |
| `entry_at` | `{ path: string }` | `TreeEntry` | The entry of a path in the last scan (`~` expands). A path outside the last scan is an error. The Explorer opens `/explorer?path=` with it. |
| `open_rule_docs` | `{ id: string }` | `null` | Opens the `docs_url` of a rule in the default browser: `open` on macOS and `xdg-open` on Linux. Only the URL of a loaded rule qualifies; a rule without `docs_url` is refused. With `dclean web`, the browser opens on the machine that runs the server, which is the local machine. |
| `reveal_path` | `{ path: string }` | `null` | Shows a path in the file manager: `open -R` on macOS, and `xdg-open` on its parent folder on Linux. Only a path of the last scan or an exact global cache path qualifies. The app checks it again: a path that no longer exists or a symlink is refused, because the file manager would follow the link. It never runs the file and changes no selection or job. With `dclean web`, the window opens on the machine that runs the server, which is the local machine. |
| `list_candidates` | none | `Candidate[]` | The cleanable artifacts of the last scan, largest first. While a scan runs, the previews of that scan so far (see `scan_found`), largest first. A folder with a valid `CACHEDIR.TAG` that no other rule matches has the rule `cachedir-tag`, named "Tagged cache, no rule". A prunable worktree entry has the rule `git-worktree-prunable`, and a folder whose `.git` file points to a missing worktree entry has the rule `git-worktree-orphan` (report only). |
| `list_caches` | none | `Candidate[]` | The global tool caches that exist, largest first. A finished scan measures them in its `caches` phase. A rule switch or an exclusion makes the next call measure them again; later calls return the same result. |
| `measure_selection` | `{ paths: string[] }` | `SelectionSize` | Measures the selected candidates together in one walk. A repeated path and a candidate inside another selected candidate count once, and a hard-linked file is reclaimable only when all its links are in the selection. A path that is not a candidate of the last scan or the caches is refused, as in `clean`. |
| `list_rules` | none | `RuleView[]` | The enabled and disabled rules, with the origin and file of each one and how much each one found in the last scan. `origin` is `builtin`, `override` (a file in `rules.d` replaces the built-in rule or the package rule with the same id), `custom` (a file in `rules.d` adds the rule), `proposed` (a `proposed-*.toml` file that the MCP server wrote), or `package` (a rule package folder of `[rules] packages`, with a `dclean-package.toml` manifest; `file` is `<name>@<version>/<file>`), or `external` (a file of `[rules] files`; `file` is its path). An error in a package or an external file fails the call with a message that names the package folder or the file. |
| `clean` | `{ paths: string[], method: 'trash' \| 'delete' }` | `CleanResult[]` | Cleans candidates of the last scan or the caches. A path that is not a candidate is refused, and so is a candidate of a rule with `command_only = true`: `run_clean_command` cleans it. While a scan runs, every path is refused with "a scan is running: wait for it to end", also a scan preview and a cache. |
| `run_clean_command` | `{ path: string }` | `CommandOutput` | Runs the official clean command of the rule of that candidate. While a scan runs, it is refused as in `clean`. |
| `start_jobs` | `{ items: JobRequest[] }` | `Job[]` | Queues one job per item and returns them in order. Each job runs on its own thread, at most 4 at once; the rest wait in the queue. A job cleans as `clean` or `run_clean_command` do and records the history the same way. An `uninstall` job moves one item of the last `plan_uninstall` result of its app to the Trash (see `plan_uninstall`). A `duplicate` job moves one member of a group of the last `find_duplicates` result to the Trash, after it checks `dev`, `ino`, the size, and the modification time of the member and of another member of its group; it records the history with the method `trash`, the rule and ecosystem `duplicate`, and the safety `caution`. A `duplicate` item that is not a member of the last result is refused, and so is the item that, with the queued and running `duplicate` jobs, would keep no copy of its group. An `empty_trash` job empties the Trash folders of `trash_status`, ignores the path of its item, takes the path of the home Trash, and records the history with the method `delete` and the rule and ecosystem `trash`; the MCP server cannot start one. An item whose path is inside, contains, or equals the path of a queued or running job is refused, and so is a path that is not a candidate (for `uninstall`, a path that is not an item of a plan), and a `trash`, `delete`, or `command` item while a scan runs, as in `clean`: it comes back as a `failed` job with the reason in `error`. Each change comes as a `job_updated` event. |
| `list_jobs` | none | `Job[]` | The queued and running jobs and the last 100 ended jobs of this session, oldest first. |
| `cancel_job` | `{ id: number }` | `null` | Cancels a job. A queued job leaves the queue. A running clean command gets SIGTERM on its process group, then SIGKILL after 3 s. A running trash or delete cannot stop midway, so the cancel is refused, and so is the cancel of an ended job. |
| `list_apps` | none | `InstalledApp[]` | The installed apps, by name: the macOS bundles (`*.app`, also in `/System/Applications`) and the Linux desktop entries, flatpaks, and snaps. It reads metadata only, so it is fast. |
| `start_apps` | none | `null` | Starts to read the installed apps and the size of each app and of its high and medium confidence leftovers on a thread, and returns at once. A running read is replaced: it sends no event after that and measures no more apps. The list and the kept sizes come in one `apps_found` event, each measured size as an `apps_progress` event, and the end as `apps_ended` (see [Events](#events)). The app measures an app once and keeps its size until an `uninstall` job of that app, so the first run is slow and the next ones send the kept sizes at once. A folder that cannot be read does not stop the run: the size of its app has `partial` with the reason. The CLI `dclean apps` reads the same sizes and blocks until they are measured. |
| `plan_uninstall` | `{ id: string }` | `Plan` | The dry run of the uninstall of an app (id without case): the app and its leftovers, each with a size, a confidence, and `needs_root`. It changes nothing on disk. `running` is true when a process of the app runs now (from `ps`); the UI warns, and the uninstall still runs. The app keeps the last plan of each app; an `uninstall` job accepts only its items. The job checks `dev` and `ino` again, never follows a symlink, fails an item with `needs_root` (dclean runs no root action yet), and records the history with the method `trash`, the app id as `rule_id`, and the ecosystem `app`. An app with the scope `system` is part of the OS: its `uninstall` jobs fail with the reason `protected`. A packaged app has the command of its manager in `command`, and dclean does not run it: `flatpak uninstall <id>`, `snap remove <name>`, `brew uninstall --cask <token>`, `sudo apt remove <pkg>`, `sudo pacman -R <pkg>`, or `sudo dnf remove <pkg>`. Its plan holds no item for the app, because the manager removes it. |
| `find_duplicates` | `{ roots: string[], minSize: number \| null }` | `Duplicates` | The groups of duplicate files of at least `minSize` bytes (1 MiB when null; an empty file never) under `roots`, or under the scan root when `roots` is empty. A file joins a group when its size, the SHA-256 of its first 64 KiB, and the SHA-256 of all of it match. The find does not follow symlinks, stays on the device of each root, skips the protected and ignored paths, and reads a root inside another root once. It blocks until the files are read, sends its progress as `duplicates_progress` events, and has no cancel. The app keeps the last result; a `duplicate` job accepts only its members. Hard links are listed in `hard_links` and never as two members of a group. dclean detects only hard links as shared storage: it does not detect APFS or btrfs clones. |
| `exclude_path` | `{ path: string, kind: 'protect' \| 'ignore' }` | `null` | Adds the path to `protected` or `ignored` in config.toml. |
| `set_rule_enabled` | `{ id: string, enabled: boolean }` | `null` | Adds the rule to `[rules] disabled` in config.toml, or removes it. For a package rule or an external rule, it adds the rule to `[rules] approved` to switch it on, or removes it from that list. A rule switched off loses its candidates at once; a rule switched on finds them at the next scan. A rule that its file in `rules.d` switches off is refused. |
| `save_rule` | `{ rule: Rule }` | `null` | Writes the rule alone to `rules.d/<id>.toml`: a new rule, a change of a user rule, or an override of a built-in rule. Refuses an invalid rule (see [Rule validation](#rule-validation)), a proposal (approve or delete it first), and a rule that a file with other rules defines. The rule loses its candidates at once and finds them again at the next scan. |
| `delete_rule` | `{ id: string }` | `null` | Removes the file of a custom or proposed rule, or of an override, which brings back the built-in rule. Refuses a built-in rule and a rule of a file with other rules. |
| `approve_rule` | `{ id: string }` | `null` | Writes a proposed rule with `enabled = true` to `rules.d/<id>.toml` and removes its `proposed-*.toml` file. |
| `test_rule` | `{ rule: Rule }` | `RuleTest` | What a draft rule finds now, without a write: a project rule in the tree of the last scan (`scanned: false` before the first scan), a cache rule at its paths on disk. Returns the count, the bytes, and the 100 largest paths. When it finds nothing, `notes` says why: for a cache rule, each path that is missing, is a symlink, is a glob without a match, or is under `protected` or `ignored`, and the matches that `min_age_days` or `min_size` skip; for a project rule, no folder of `dirs` next to `markers` in the last scan. `home_paths` lists each absolute path below the home folder with its `~/` form. It never runs a clean command and never deletes. Refuses an invalid rule. |
| `export_rules` | `{ ids: string[], path: string \| null }` | `string` | The rules `ids` as the TOML text of one rule file, one `[[rule]]` table each. Only the desktop app passes `path` (`~/` expands), the file of its save dialog, and then it also writes the text to that file; the HTTP route takes no `path`, and the browser downloads the text. An unknown id fails with its id before the write. A file without a rule that has a `clean_cmd` loads again through `[rules] files`; a rule with a `clean_cmd` loads only from `rules.d`. |
| `rule_draft_from` | `{ path: string }` | `Rule` | A draft cache rule for the folder at `path`, for the author to complete: the folder as its only path (`~/...` below the home folder), the id and the name from the folder name, safety `caution`, and a `restore` text to fill in. Writes nothing. Refuses a path that is not absolute, does not exist, or is a symlink. |
| `preview_rule_import` | `{ text: string }` | `RuleImportCheck[]` | What `import_rules` does with each `[[rule]]` of a TOML text, and writes nothing. `status` is `new`, `replaces` (with the origin of the rule with the same id in `replaces`), or `invalid` (with the reason in `reason`). A rule is invalid when `save_rule` refuses it or when the text holds its id more than once. A text over 1 MiB, a text that is not TOML, a text without a `[[rule]]`, and an unknown key or field fail the whole call. The CLI (`dclean rules import`) and the UI dialog Import TOML show this preview before they save. |
| `import_rules` | `{ text: string, onlyValid: boolean }` | `string[]` | Checks the text as `preview_rule_import` does, then saves each rule as `save_rule` does, and returns their ids. With an invalid rule it writes nothing, unless `onlyValid` is true: then it saves only the valid rules. A text without a valid rule fails. It writes every rule to a temporary file first, so a failed write saves nothing; a failed rename after that names the rules that it saved. The UI checks that each picked file has at most 1 MiB before it reads it. |
| `get_config` | none | `ConfigView` | The effective config and the config folder. |
| `disk_usage` | `{ path: string \| null }` | `DiskUsage` | Total, used, and free bytes of the volume of the path (the root when `null`), from `statvfs`, its mount point, and the count of its local snapshots. `dclean df` shows the same count in `local_snapshots` of its JSON and in a `note:` line of its text. |
| `trash_status` | `{ refresh: boolean }` | `TrashStatus` | The size and item count of the Trash: the home Trash, and the Trash of the volume of the scan root when it is another volume. A folder that cannot be read, for example without Full Disk Access on macOS, gives `accessible: false`. Measured once, and again after a `trash`, `uninstall`, `duplicate`, or `empty_trash` job, or when `refresh` is true. |
| `history` | `{ filter: HistoryFilter \| null }` | `HistoryEntry[]` | The cleanups that match the filter, newest first. The app, the CLI, and the MCP server record each cleanup in `history.db` in the config folder (see [History store](#history-store)). |
| `analysis` | `{ filter: AnalysisFilter \| null }` | `Analysis` | The metrics of the Analysis section, computed from `history.db` (see [Analysis metrics](#analysis-metrics)). Each filter field narrows the cleanups: `since` and `until` (Unix seconds), `method`, `ecosystem`, `rule_id`, `ok`, and `project` (text that the project folder contains). |
| `scan_diff` | `{ root: string \| null }` | `ScanDiff` | The newest scan snapshot of the root (the current root when `null`) against the snapshot before it (see [Scan comparison](#scan-comparison)). A root that does not exist is an error. `dclean diff` prints it. |
| `check_alerts` | `{ root: string \| null }` | `AlertCheck` | The `[[alerts]]` rules of `config.toml` against the newest scan snapshot of the root (the current root when `null`) and the newest earlier snapshot of it with the same rules (see [Growth alerts](#growth-alerts)). It reads `config.toml` again on each call. A root that does not exist is an error. `dclean alerts check` prints it. |
| `docker_storage` | none | `DockerStorage` | What the local Docker engine reports, read-only: `docker context inspect` and `docker system df --format '{{json .}}'`, each with a 5 s limit. dclean runs the first `docker` on PATH, else the first of `/usr/local/bin/docker`, `/opt/homebrew/bin/docker`, `~/.docker/bin/docker`, and `/Applications/Docker.app/Contents/Resources/bin/docker`, because the desktop app on macOS gets the PATH of launchd. `state` is `ok`, `missing_cli`, `engine_unavailable` (`docker system df` failed: the engine is stopped or refuses access), `timeout` (it ran past the limit), `unsupported` (output that is not the JSON lines), or `remote`. The endpoint is the host of the current context; when `docker context inspect` fails, it is the value of `DOCKER_HOST`. An endpoint that does not start with `unix://` gives `remote`, and dclean does not query it. `categories` has the images, containers, volumes, and build cache with their count, active count, size, and the engine estimate of reclaimable bytes. `reclaimable_bytes` is the sum of the estimates without volumes, because volumes can hold user data, and is 0 unless `state` is `ok`. These are engine estimates, apart from host disk usage. `dclean docker` prints it. |
| `mcp_status` | none | `McpStatus` | The `[mcp]` settings, the command that registers the MCP server in Claude Code (`claude mcp add dclean -- dclean mcp`), and `link_live`: true when an app answers a `state` request on the GUI link socket now (see [MCP link](#mcp-link)). A socket file that no app answers is not live. |
| `set_mcp_config` | `{ mcp: McpConfig }` | `null` | Writes `[mcp] enabled`, `allow_trash`, and `gui_link` to config.toml and keeps the other sections. The MCP server reads them when it starts, and the Tauri app and `dclean web` serve the GUI link only when they start with it on. |
| `mcp_stats` | none | `McpStats` | The totals of every MCP tool call in `history.db`: the calls, the errors, and the bytes moved to the Trash, by tool (most calls first) and by day (UTC), and the last call. |
| `mcp_calls` | `{ limit: number }` | `McpCall[]` | The newest MCP tool calls, newest first. |
| `list_folders` | `{ path: string \| null }` | `FolderList` | The sub-folders of an absolute path (the home folder when `null`), sorted by name, for the folder browser of the web UI. It lists no files and does not follow symlinks: it skips a symlink to a folder and refuses a symlink as `path`. The desktop app picks a folder with the native dialog of `tauri-plugin-dialog` (`api.pickFolder`) and does not need it. |
| `scan_roots` | none | `ScanRoot[]` | The saved scan roots of `[scan] roots` in config.toml, in order, each with `exists`: false when the folder is missing now, for example on a disconnected volume. The first root is the default root of `start_scan`. The scope picker lists them, and choosing one starts `start_scan` with its path. |
| `add_scan_root` | `{ path: string }` | `ScanRoot[]` | Appends a folder to `[scan] roots` in config.toml and returns the new list. Refuses a path that is not absolute or `~/`, a path that is not a folder, and a duplicate: two paths are the same root when they are equal after `~` expands, also with a trailing `/`. A failed write of config.toml is an error, and the list stays as it was. A save writes config.toml again without its comments. |
| `remove_scan_root` | `{ path: string }` | `ScanRoot[]` | Removes a root from `[scan] roots` in config.toml, also a missing folder, and returns the new list. A path that is not a saved root is refused. |
| `report_ui_state` | `{ state: GuiState }` | `null` | The UI tells the app what it shows. See [MCP link](#mcp-link). |

### Rule validation

`save_rule`, `preview_rule_import`, `import_rules`, `test_rule`, and the MCP tool `propose_rule` check a rule with `Rule::validate` in `dclean-core`. The `id` has 1 to 64 lowercase letters, digits, or dashes, and the `name` is not empty. A project rule has `markers` and `dirs` and no `paths`; a cache rule has `paths` and no `markers` or `dirs`. A marker or a dir is a file or folder name: no `/`, not `.` or `..` (a marker can start with `*` to match a suffix). A path starts with `/`, `~/`, or an XDG root, has no `..`, and is not a top folder (such as `/home`), the home folder, or a folder that holds the home folder. A path can use the glob patterns `*`, `?`, `[...]`, and `**` of the [rule format](/dclean/reference/rules/#custom-paths-and-globs); the folder before a `**` is not the home folder, an XDG root, or a folder that holds one of them. A `clean_cmd` is not empty.

## History store

`history.db` is an SQLite database in the config folder, in WAL mode, so the app, `dclean web`, the CLI, and the MCP server can write at the same time. `PRAGMA user_version` holds the schema version of `crates/app/src/history.rs`. dclean keeps no history of another schema version: it deletes such a file, logs its path to stderr, and creates it again. When the file cannot open, the app writes the error to stderr and keeps the history of that run in memory.

- `events`: one row for each cleanup: `at` (Unix seconds), `path`, `method`, `freed_bytes`, `ok`, `error`, `rule_id`, `ecosystem`, and `project`.
- `scan_snapshots`: one row for each finished scan: `at`, `root`, `total_bytes`, `cleanable_bytes`, `candidates`, and `ecosystems` (a JSON object of the cleanable bytes for each ecosystem), `projects` (a JSON object that maps each project folder to `[cleanable bytes, newest mtime]`; the mtime is the newest of the project folder and its marker files, in Unix seconds), and `rules_hash` (the SHA-256 of the enabled rules and the protected and ignored folders of the scan; empty in a snapshot from before schema version 3). Snapshots hold totals only, no file names or contents, and dclean keeps every row.
- `mcp_calls`: one row for each call of an MCP tool, a success or an error: `at`, `tool`, `ok`, `error`, `trashed_bytes` (the bytes that a `trash` or an `uninstall` call moved to the Trash, from its result), and `args` (a summary of the arguments of at most 200 characters: the paths, the path, the app id, the section, or the root, else every value). `dclean mcp` records each call in `call_tool` of `crates/mcp/src/lib.rs`.

### Scan comparison

`scan_diff` reads the two newest snapshots of one root. Snapshots of another root never count, so a scan of a sub-folder does not compare with a scan of its parent.

- With no snapshot or one snapshot, `reason` says so, the totals are `null`, and the groups are empty.
- `total` and `cleanable` compare the scanned size and the cleanable bytes. Each `Delta` has `current`, `previous`, `change` (negative when the value went down), and `percent` (`null` when `previous` is 0).
- `by_ecosystem` and `by_project` hold each ecosystem and each project folder of either snapshot, largest change first, with a status: `new` (only in the newest scan), `gone` (not in the newest scan: cleaned, moved, renamed, or no rule matches it now), `grown`, `reduced`, or `unchanged`. The UI and the CLI show `gone` as "not found now" and hide `unchanged`.
- `caution` is set when the `rules_hash` of the two snapshots differ, or when the previous snapshot has none: then a change can come from the rules and not from the disk.

### Growth alerts

`check_alerts` reports each enabled `[[alerts]]` rule of `config.toml` whose growth reached a threshold. It only reads `scan_snapshots`: it writes nothing and never cleans.

- The current snapshot is the newest snapshot of the root. The baseline is the newest earlier snapshot of the same root with the same non-empty `rules_hash`. A snapshot under other rules never counts, so a change of the rules does not alert.
- With no snapshot, with no baseline, or when the newest snapshot has no `rules_hash`, `reason` says so and `alerts` is empty.
- `scope` selects the bytes: `total` (the scanned size), `cleanable`, `ecosystem` (the cleanable bytes of the ecosystem in `key`), or `project` (the cleanable bytes of the project folder in `key`). A key that is in neither snapshot does not alert.
- A rule fires when the growth reaches `growth_bytes` or `growth_percent` (at least one of them is set). Only growth counts. A baseline of 0 has no percent, so only `growth_bytes` can fire then.
- A rule with `root` applies only to that root; a rule without it applies to every root. A rule with `enabled = false` never fires.
- Each check compares two snapshots only, so the next scan without growth clears the alert.

### Analysis metrics

`analysis` computes each metric from the cleanups that match the filter, except where a metric says otherwise.

- `freed_bytes`, `cleanups`, `failures`: the bytes that the successful cleanups freed, the number of cleanups, and the number of failed cleanups.
- `by_day`: for each UTC day with a cleanup, oldest first: the bytes freed, the part of them moved to the Trash (`trashed_bytes`), the successful cleanups, and the failures.
- `by_ecosystem` and `by_project`: the bytes freed, the cleanups, and the failures of each ecosystem or project folder, largest first; `by_project` keeps the 20 largest.
- `failing_rules`: each rule with a failed cleanup, with its failures, its cleanups, and the error and path of its last failure.
- `regrowth`: the cleanable bytes of a project in the newest scan snapshot after its last successful clean, for each project that the snapshot of a root that contains it still lists.
- `stale`: a project in the newest snapshot of each root whose folder and marker files did not change for 30 days, with its cleanable bytes. Only the `project` filter applies.
- `recommendations`: at most three of each kind: `regrowing` for a regrowth of 100 MiB or more, `failing` for a rule with three failures or more, and `stale` for a stale project of 100 MiB or more.
- `ecosystems` and `rule_ids`: the values of all the cleanups, for the filter menus.

## Events

Each event is one JSON object `{ type, data }`: `type` is the kind of the event, and `data` is its payload.

| `type` | `data` | When |
| --- | --- | --- |
| `scan_progress` | `ScanProgress { phase: 'tree' \| 'matching' \| 'measuring' \| 'caches', elapsed_ms: number, entries_per_sec: number, entries: number, bytes: number, current: string, unreadable: number, candidates: number, cleanable_bytes: number }` | At most 10 times a second while the scan reads the tree (`phase: 'tree'`), and once when each later phase starts: `matching` (the project rules), `measuring` (the candidates), and `caches` (the global caches). The later events carry the totals of the tree, and `current` is the scan root. `elapsed_ms` counts from the start of the scan. `entries_per_sec` is the speed of the tree phase. `candidates` and `cleanable_bytes` count the previews so far. |
| `scan_found` | `Candidate` | When the scan finds a project artifact, while the scan continues. It is a preview: its sizes are the size in the scan tree, not measured. A cleanup of it is refused until the scan ends. When the scan finishes, `list_candidates` returns the measured candidates in place of the previews. Global caches are not streamed. |
| `scan_ended` | `AppState` | Once when a scan ends, with `outcome`: `finished` (`summary` is set), `cancelled` (no summary, no error, and no candidates), or `failed` (`error` says why). A scan that a newer scan replaced sends no event after the replacement. |
| `state_updated` | `AppState` | When a cleanup, clean command, rule toggle, or path exclusion changes the scan summary or in-memory tree. On HTTP, also as a snapshot of the current state (see below), so `scanning` can be `true`. |
| `gui_command` | `GuiRequest` | When an MCP `gui_*` tool sends a request. See [MCP link](#mcp-link). |
| `job_updated` | `Job` | When a job is queued or refused, changes its state, ends, or prints a line. The events of one job come in the order of its changes. |
| `duplicates_progress` | `DuplicatesProgress` | During a `find_duplicates`: at each phase change, at most 10 times a second within a phase, and once more with the totals at the end. |
| `apps_started` | `string[]` | When `start_apps` starts, with the app folders that it reads. |
| `apps_found` | `AppsFound { apps: InstalledApp[], sizes: AppSize[] }` | Once per run, before any `apps_progress`: the installed apps by name, and the sizes kept from an earlier run. |
| `apps_progress` | `AppsProgress { done: number, total: number, current: string, size: AppSize }` | Each time an app without a kept size is measured. `done` counts the apps with a size so far of `total`, the kept sizes included, and `current` is the name of the app of `size`. |
| `apps_ended` | `AppsEnded { apps: number, partial: number, duration_ms: number }` | Once when the run ends. `partial` counts the apps whose size has `partial`. A run that a newer run replaced sends no event after the replacement. |

Tauri: `listen('app_event', ...)`. HTTP: `GET /api/events` (SSE), one unnamed message per event, with `data: <json>`. `client.ts` delivers each event to the listeners of its `type`.

The SSE stream sends a `state_updated` snapshot of the current state first, on each connect and reconnect. A client that falls more than 256 events behind loses the missed events and gets a new snapshot in their place. So an SSE client never misses the end of a scan.

## Types

The names are the names of the Rust types; `bindings.ts` is the reference.

- `AppState { root: string, scanning: boolean, summary: ScanSummary | null, error: string | null, outcome: 'finished' | 'cancelled' | 'failed' | null }`: `outcome` is null before the first scan and while a scan runs.
- `ScanSummary { total_bytes, entries, unreadable, unreadable_paths: Unreadable[], cleanable_bytes, candidates, duration_ms }`. `unreadable` counts the entries that the scan could not read; when it is above 0, the totals are incomplete and lower than the real use. `unreadable_paths` holds the first 50 of them.
- `Unreadable { path, operation: 'read_dir' | 'metadata' | 'read', reason: 'denied' | 'missing' | 'error' }`. `read_dir` is a folder that could not be listed, `metadata` an entry whose size and type could not be read, and `read` a file whose content `find_duplicates` could not read. `denied` is a permission error, and `missing` an entry that went away during the scan. dclean never raises its privileges: the UI and `dclean scan` tell the user to give Full Disk Access on macOS or read permission on Linux.
- `TreeEntry { node, name, size, is_dir, descendants, cleanable_bytes, ecosystem: string | null }`
- `PathCrumb { node, name }`
- `Candidate { path, size, logical_bytes, reclaimable_bytes, estimated: boolean, size_notes: SizeNote[], rule_id, rule_name, ecosystem, safety: 'safe' | 'caution' | 'dangerous', marker: string | null, clean_cmd: string | null, docs_url: string | null, restore: string, project: string | null }`. `size` is the disk usage (`st_blocks * 512`, each hard-linked file once), `logical_bytes` is the sum of the file sizes (`st_size`), and `reclaimable_bytes` is the disk usage that a cleanup of the candidate alone frees. `estimated` is `true` when a note of `size_notes` is `clones`, `unreadable`, or `snapshots`.
- `SelectionSize { count, size, logical_bytes, reclaimable_bytes, estimated: boolean, size_notes: SizeNote[] }`: the three sizes of a selection, measured together. `count` is the number of distinct selected candidates.
- `SizeNote`: `'hard_links' | 'sparse' | 'compressed' | 'clones' | 'unreadable' | 'snapshots' | 'cloud_only'`, why a size can differ from what a cleanup frees.
  - `hard_links`: a file has a hard link outside the measured paths, so its blocks stay after the cleanup and are not in `reclaimable_bytes`.
  - `sparse`: a file has holes, so its logical size is above its disk usage.
  - `compressed`: the filesystem compresses a file (macOS), so its logical size is above its disk usage.
  - `clones`: the filesystem (APFS, Btrfs, XFS, ZFS, or bcachefs, or a filesystem whose type statfs cannot read) can share blocks between files through clones or reflinks, so a cleanup can free less than `reclaimable_bytes`.
  - `unreadable`: an entry could not be read, so its bytes are not in the totals.
  - `snapshots`: the volume has local snapshots (APFS Time Machine, ZFS, or snapper on Btrfs). A snapshot keeps the blocks of the deleted files until it expires, so free space can grow later than the cleanup. `reclaimable_bytes` does not subtract them; the note makes it an estimate.
  - `cloud_only`: a file or folder is in the cloud only (a dataless File Provider entry on macOS, such as iCloud Drive). It counts in `logical_bytes` only, never in `size` or `reclaimable_bytes`, and the measure and the scan never read a dataless folder, because a read downloads it. The note is exact, not an estimate.
- `RuleView { id, name, ecosystem, safety, kind: 'project' | 'cache', markers, dirs, paths, clean_cmd, docs_url, restore, enabled, min_age_days, min_size, keep_newest, command_only, origin: 'builtin' | 'override' | 'custom' | 'proposed' | 'package' | 'external', file: string | null, found_bytes, found_count }`
- `Rule { id, name, ecosystem, safety, markers, dirs, paths, clean_cmd, docs_url, restore, enabled, min_age_days, min_size, keep_newest, command_only }`: the fields of a rule in a file in `rules.d`.
- `RuleTest { scanned, count, bytes, paths: { path, bytes }[], notes: string[], home_paths: { path, portable }[] }`
- `CleanResult { path, ok: boolean, freed_bytes, error: string | null }`
- `CommandOutput { command, status: number | null, stdout, stderr }`
- `ConfigView { dir: string, config: Config }`
- `DiskUsage { total_bytes, used_bytes, free_bytes, mount: string, local_snapshots: number | null }`: `local_snapshots` counts the local snapshots of the volume: `/usr/bin/tmutil listlocalsnapshots` on APFS (2 s limit, no root), the entries of `.zfs/snapshot` on ZFS, and the entries of `.snapshots` (snapper) on Btrfs. It is `null` when snapshot analysis is unavailable: another filesystem, Btrfs without snapper, or a failed or slow count. The app keeps a count per device for 60 s. Free space does not include the purgeable space of macOS.
- `TrashStatus { bytes, items, accessible: boolean, dirs: string[] }`
- `DockerStorage { state: DockerState, endpoint: string | null, categories: DockerCategory[], reclaimable_bytes }` and `DockerCategory { kind: 'images' | 'containers' | 'volumes' | 'build_cache', count, active, size_bytes, reclaimable_bytes }`. `DockerState` is `'ok' | 'missing_cli' | 'engine_unavailable' | 'timeout' | 'unsupported' | 'remote'`. The Docker CLI rounds each size to four digits with decimal units, so a size is an estimate.
- `FolderList { path, parent: string | null, folders: Folder[] }` and `Folder { name, path, readable: boolean }`. `parent` is `null` at `/`; `readable` is `false` when dclean cannot list the folder.
- `ScanRoot { path, exists: boolean }`. `path` is the text of `[scan] roots`, `~` included; `exists` is `false` when the folder is missing now.
- `HistoryEntry { at: string (RFC 3339), path, method: 'trash' | 'delete' | 'command', freed_bytes, ok: boolean, error: string | null, rule_id, ecosystem, project: string | null, safety: 'safe' | 'caution' | 'dangerous', command: string | null }`: `safety` is the safety level of the rule when the cleanup ran (`caution` for an app uninstall, `dangerous` for emptying the Trash), and `command` is the exact command of a cleanup by command
- `ScanDiff { root, current_at: string \| null, previous_at: string \| null, reason: string \| null, caution: string \| null, total: Delta \| null, cleanable: Delta \| null, by_ecosystem: GroupDelta[], by_project: GroupDelta[] }`, `Delta { current, previous, change, percent: number \| null }`, and `GroupDelta { key, status: 'new' \| 'gone' \| 'grown' \| 'reduced' \| 'unchanged', delta: Delta }`. The times are RFC 3339.
- `AlertCheck { root, current_at: string \| null, baseline_at: string \| null, reason: string \| null, alerts: Alert[] }` and `Alert { rule_id, scope: 'total' \| 'cleanable' \| 'ecosystem' \| 'project', key: string \| null, baseline, current, change, percent: number \| null, growth_bytes: number \| null, growth_percent: number \| null, command }`. `baseline` and `current` are bytes, and `growth_bytes` and `growth_percent` are the thresholds of the rule. `command` is the CLI command that shows what grew: `dclean scan <root> --ecosystem <key>`, `dclean scan <project>`, or `dclean diff <root>`.
- `McpStatus { config: McpConfig, register_command: string, link_live: boolean }` and `McpConfig { enabled: boolean, allow_trash: boolean, gui_link: boolean }`
- `McpStats { calls, errors, trashed_bytes, last_call: McpCall | null, tools: McpToolStats[], by_day: McpDay[] }`, `McpToolStats { tool, calls, errors, trashed_bytes, last_at: string (RFC 3339) }`, and `McpDay { day: string (YYYY-MM-DD), calls, errors, trashed_bytes }`
- `McpCall { id, at: string (RFC 3339), tool, args: string, ok: boolean, error: string | null, trashed_bytes }`
- `HistoryFilter { since?: number (Unix seconds), method?: 'trash' | 'delete' | 'command', ok?: boolean, limit?: number }`: each field is optional, and a missing or null field does not filter.
- `JobRequest { path: string, action: 'trash' | 'delete' | 'command' | 'uninstall' | 'empty_trash' | 'duplicate' }`
- `Job { id: number, path, action, state: 'queued' | 'running' | 'done' | 'failed' | 'cancelled', freed_bytes, error: string | null, output: string[] }`. `output` holds the last 200 lines of a clean command, stdout and stderr together.
- `InstalledApp { id, name, version: string | null, path, source: 'bundle' | 'desktop' | 'flatpak' | 'snap' | 'brew' | 'deb' | 'rpm' | 'pacman' | 'appimage', package: string | null, scope: 'user' | 'root' | 'system' }`. `id` is the bundle id on macOS and the name of the desktop file on Linux, or the cask token of a cask without an installed bundle. dclean finds the owner of an app in the package databases without root and never guesses it from a name: `brew` is a bundle that the `app` artifact of a Homebrew cask names (from `Caskroom/<token>/.metadata`), or the `Caskroom/<token>` folder of a cask without an installed bundle; `deb`, `pacman`, and `rpm` are desktop entries of an installed package (from `/var/lib/dpkg`, `/var/lib/pacman/local`, and `rpm -qf`), with the package and its version; `appimage` is the `*.AppImage` file that the `Exec` line of a desktop entry runs. A desktop entry that no package owns stays `desktop`. `scope` says who can remove the app: `user` (the current user), `root` (an administrator, root, or the package manager: another owner, a folder the user cannot write, a system flatpak, or a snap), or `system` (under `/System` or protected by SIP on macOS; dclean never removes it).
- `AppSize { path, app_bytes: number | null, leftover_bytes, partial: string | null }`. `path` is the path of the app. `app_bytes` is the bundle, the flatpak app folder, or the `.snap` files, and `null` for a plain desktop entry. `leftover_bytes` counts the high and medium confidence leftovers. `partial` says why the sizes are incomplete: the first folder or entry that cannot be read, for example `cannot read /path (denied) and 2 more`. It is null when every entry was read.
- `Plan { app: InstalledApp, items: PlanItem[], command: string | null, running: boolean }` and `PlanItem { path, size, confidence: 'high' | 'medium' | 'low', needs_root: boolean, dev, ino }`. The app comes first, then the leftovers by confidence and size.
- `Duplicates { roots: string[], groups: DuplicateGroup[], hard_links: HardLinkSet[], unreadable: Unreadable[], errors, changed }`: `roots` are the real paths that were read, `groups` come with the most wasted bytes first, `unreadable` holds the first 50 entries that could not be read and `errors` counts all of them, and `changed` counts the files that changed while they were read (they are in no group). `DuplicateGroup { len, hash, files: DuplicateFile[] }` holds at least two inodes, one path each, with the hex SHA-256 in `hash`. `DuplicateFile { path, len, dev, ino, modified_secs }`, with the modification time in seconds since the Unix epoch. `HardLinkSet { len, paths: string[] }` lists the paths of one inode: they share one copy on disk, so removing one frees nothing.
- `DuplicatesProgress { phase: 'listing' | 'sizes' | 'hashing', files, bytes, total, groups }`. In `listing`, `files` and `bytes` count the files of at least the smallest size so far. In `sizes`, they are the totals of the listing. In `hashing`, `files` of `total` file reads are done and `bytes` are read; A file above 64 KiB whose first 64 KiB match another file is read again in full, and `total` grows when those reads are known. `groups` counts the groups found so far.
- `Filter { query, safety: Safety[], ecosystem, min_bytes }`, each field nullable, in `crates/app/src/types.rs`. In a request, `null` keeps that filter; an empty `ecosystem` means all ecosystems. The GUI link carries it typed, so the link refuses a filter of another shape.
- `GuiRequest`: `{ cmd: 'state' } | { cmd: 'navigate', section: string } | { cmd: 'set_filter', filter: Filter } | { cmd: 'select', paths } | { cmd: 'rescan', root: string | null }`
- `GuiState { section: string, sections: string[], root, scanning, filter: Filter, shown, selected: string[], selected_bytes }`. `filter` is `null` when no section reports it.

Sizes are bytes as `number` (safe up to 2^53).

## HTTP transport

- `dclean web [--port N] [--no-open]` binds `127.0.0.1` only (port 0 by default, so the OS picks one), prints the URL, and opens the browser.
- The URL carries a random session token: `http://127.0.0.1:PORT/?token=T`. The UI keeps it in `sessionStorage` and sends it as `Authorization: Bearer T`; the SSE URL takes it as `?token=T`. A request without the right token gets 401. The server also refuses a `Host` header that is not `127.0.0.1:PORT` or `localhost:PORT` (protection against DNS rebinding).
- The server serves the built UI (`apps/desktop/dist`, embedded in the binary at build time) at `/`.

## MCP link

The MCP `gui_*` tools of `dclean mcp` drive the open UI. A section is a tab of the UI; a route declares it in `staticData.section` (`apps/desktop/src/features/shell/sections.ts`), and the UI reports the ids in `sections`. Set `[mcp] enabled = true` in config.toml; `gui_link = true` is the default. The Tauri app and `dclean web` then serve the Unix socket `<config dir>/gui.sock` (mode 0600). If another process already answers on it, the second app logs the reason to stderr and runs without the link.

1. The MCP server sends one JSON line `GuiRequest` and reads one JSON line `GuiResponse`: `{ status: 'ok', state: GuiState }` or `{ status: 'error', message }`. The protocol is in `crates/app/src/ipc.rs`.
2. The app refuses `navigate` to a section id that is not in the `sections` of the last report, and a request that does not parse, such as `set_filter` with a filter that is not a `Filter` (`bad request: ...`). It sends any other request to the UI as the `gui_command` event. For `rescan`, the app starts the scan itself first.
3. The UI applies the request. The shell opens the section for `navigate`. A section applies its own commands, through the `guiLink` part in `staticData.section` of its route: the cleanup section sets its filters and its selection. Then the UI calls `report_ui_state`.
4. The app waits up to 1 s for that report and answers with it. `root` and `scanning` come from the app.

The UI also calls `report_ui_state` 150 ms after the section, the filters, or the selection change. Until a UI reports, the app answers `the dclean UI is not open`.

## JSON documents

Each `--json` output of the CLI and each JSON result of an MCP tool is one JSON object with `schema_version` at the top level. `json_document` in `crates/app/src/types.rs` adds it, from `JSON_SCHEMA_VERSION`. A list is under a named key: `rules --json` prints `{ schema_version, rules }`, `history --json` prints `{ schema_version, history }`, `apps list --json` prints `{ schema_version, apps }`, `alerts list --json` prints `{ schema_version, config, rules }`, and `rules import --json` prints `{ schema_version, checks, ids }`. The MCP tools `list_caches`, `list_rules`, `list_apps`, and `uninstall` return `{ schema_version, caches }`, `{ schema_version, rules }`, `{ schema_version, apps }`, and `{ schema_version, jobs }`.

The version is 1. A script reads `schema_version` first and stops on a version that it does not know.

`dclean scan --stream` prints one JSON line `{ schema_version, type, data }` for each `scan_progress` and `scan_found` event and for the last `scan_ended` event. `type` and `data` are as in [Events](#events).

- A new field or a new value of an enum keeps the version. A script ignores a field that it does not know.
- A removed or renamed field, a changed type, or a changed meaning raises the version.

A cleanup uses two documents, in the same types for every interface:

- `CleanPlan { schema_version, total_bytes, logical_bytes, reclaimable_bytes, estimated: boolean, size_notes: SizeNote[], items: CleanPlanItem[] }` and `CleanPlanItem { path, size, logical_bytes, reclaimable_bytes, rule_id, safety, action: 'trash' | 'delete' | 'command' | 'ignore', clean_cmd: string | null }`: what `dclean clean --dry-run --json` prints. The totals of the plan come from `measure_selection` over all the items, so `total_bytes` is the disk usage with each shared byte once. A plan only describes the cleanup: the app checks each item again (its rule, and `dev` and `ino`) when the cleanup runs.
- `CleanReport { results: CleanItemReport[], freed_bytes, trashed_bytes, remaining_reclaimable_bytes, failed }` and `CleanItemReport { path, method: 'trash' | 'delete' | 'command', ok: boolean, freed_bytes, trashed_bytes, error? }`: what `dclean clean --json` prints. `trashed_bytes` is in the Trash and is freed only when the Trash is emptied.

With `--group-by`, both documents also have `groups`.

A run prints at most one document. When a command fails with `--json`, the CLI prints `{ schema_version, "error": { message } }` on stdout, prints nothing on stderr, and exits with 1. A cleanup that fails for some items prints only its `CleanReport`, with `failed` above 0, and no `error` document. A scan that Ctrl-C stops prints no document. The `error` document is part of version 1.

### Storage reports

`dclean report [ROOT] --json` and `dclean schedule run NAME` write one report document. The CLI builds it from `App::scan`, `App::list_children`, and `App::list_candidates`; it is not an operation of `dclean-app`, and the UI and the MCP server do not have it.

- `Report { schema_version, schedule: string | null, root, started_at, ended_at, total_bytes, entries, cleanable_bytes, unreadable, partial: boolean, top: ReportEntry[], candidates: ReportCandidates }`. `root` starts with `~` when it is in the home folder. `started_at` and `ended_at` are RFC 3339 in UTC. `partial` is `true` when `unreadable` is above 0; the scan still exits with 0, so a script reads `"partial": true` before it trusts the totals.
- `ReportEntry { name, size, is_dir }`: the 10 largest entries of the root, by name only.
- `ReportCandidates { count, bytes, by_ecosystem: { [ecosystem]: bytes }, top: ReportCandidate[] }` and `ReportCandidate { path, size, rule_id, safety }`: `path` is relative to the root, and `top` holds the 10 largest. A candidate outside the root is not counted.

The report redacts these fields: it has no unreadable path (only their count), no entry of the root that could not be read, no `clean_cmd`, `docs_url`, `restore`, `marker`, or project path, no environment variable, and no file content. With `--output FILE`, the same bytes go to a temporary file in the folder of FILE, which is then renamed to FILE with mode 0600, and stdout is empty. A failed scan or write exits with 1 and the `error` document, and leaves no file.

`dclean schedule list --json` prints `{ schema_version, schedules: ScheduleView[] }`:

- `ScheduleView { name, root, every: 'daily' | 'weekly', at: 'HH:MM', paused: boolean, created_at, health, last_run: ScheduleStatus | null }`.
- `ScheduleStatus { schema_version, schedule, started_at, ended_at: string | null, exit_code: number | null, error: string | null, partial: boolean, report: string | null }`: the file `schedules/NAME.status.json`. A run writes it when it starts, with `ended_at` and `exit_code` at `null`, and again when it ends. `report` is the path of `reports/NAME.json`.
- `health` is the first of these that applies: `paused`; `running` (a run holds `schedules/NAME.lock`); `interrupted` (the last run has no `ended_at` and no run holds the lock); `failed` (`exit_code` is not 0); `missed` (the last start, or the creation when no run started, is older than the period plus one hour); `partial`; `never` (no run yet); `ok`.

`dclean schedule run NAME` prints nothing when it works. When it fails, it prints the `error` document on stderr and exits with 1. A run that starts while another run of the same schedule holds the lock fails with "a run of NAME is still running" and does not change the status or the report. The schedule commands refuse to run as root.

## Exit codes

The CLI exits with one of three codes. A script branches on the code first and then reads the document.

- `0`: the command is done.
- `1`: the command failed, a cleanup is partial (`failed` above 0), or Ctrl-C cancelled it. `dclean clean --jobs` reports each cancelled item with `ok: false` and `error: "cancelled"`.
- `2`: a usage error from the argument parser. Stderr has the usage text, and stdout is empty, also with `--json`.

## Errors

A failed operation returns `AppError { message: string }`: from Tauri as the rejected value of `invoke`, from HTTP with that JSON body and status 400 (bad arguments), 404 (unknown command), or 500 (the operation failed). A missing token gives 401 and a foreign `Host` gives 403. The client throws an `ApiError` (an `Error` with that message) with `kind`, `status`, and `command`. The kind is `session` for 401, `host` for 403, `bad-request` for 400, `not-found` for 404, `server` for a failed operation and for every Tauri error, and `network` when dclean does not answer. The UI picks the copy of its error pages from the kind.
