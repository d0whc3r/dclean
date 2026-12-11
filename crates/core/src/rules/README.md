# Built-in cleanup rules

Each `<ecosystem>.toml` file in this folder holds the built-in rules of one ecosystem, and each rule in it has that `ecosystem`. dclean loads the files in name order from the list in `crates/core/src/rules.rs`. A rule id must be unique across all the files. A duplicate fails the load and names both files.

## Rule fields

- A project rule: a directory named in `dirs` is an artifact when a sibling entry matches one of `markers` (an exact name or `*.ext`). No two project rules share both a dir and a marker, so the order of the files never changes which rule matches.
- A global rule: `paths` are cache folders or files. `~/` is the home folder. A path that does not exist on this machine is skipped, and a symlink is never a candidate. A `*`, `?`, or `[...]` in a path component matches the names of one folder level, for example `~/.gemini/tmp/*/checkpoints`, and a `**` component matches zero or more folder levels, for example `~/ide-data/vscode-*/**/CachedData`. A path cannot end in a bare `*` unless the rule sets `keep_newest`. A path on the deny list of `src/protect.rs` is refused: the filesystem root and each folder directly in it, such as `/tmp`, the home folder and the folders that hold it, and each system folder and each folder directly in it, such as `/usr/lib` or `C:\Windows\System32`. A path, a `dirs` name, or a `markers` name with U+FFFD is refused too.
- `keep_newest`: for each path, the N newest matches by mtime are not candidates, for example the installed version of a tool next to its old versions. The default is 0.
- `safety`: `safe` is regenerated automatically, `caution` means a large download again or lost local state, and `dangerous` can lose data.
- `description`: optional text for what the other fields cannot say. The rule details show it after the text that dclean builds from the fields.
- `restore`: how the content comes back after a cleanup. The UI shows it.
- `clean_cmd`: the official clean command of the tool. A project rule runs it in the project folder (the parent of the artifact), and a global rule runs it in the home folder.
- `docs_url`: the official page of the tool that documents `clean_cmd`. Every built-in rule with a `clean_cmd` has one.
- `manual_cmd`: the command of the tool that removes one item, such as `limactl delete <instance>`. The Tool caches table offers it to copy. A built-in rule names its official page in `[rule.disposition]` as `manual`; a rule whose tool documents no such command has none. When the tool prompts before it removes, the command has the documented flag that skips the prompt, because the confirmation of dclean replaces it.
- `[[rule.items]]`: what "Remove one…" in the Tool caches table offers: each table lists the items of one kind, such as the images of an engine, and says how to remove one. dclean lists them only when the user opens the dialog, runs the removal as a job after a confirmation, and the MCP server never removes an item. Keys:
  - `name`: the kind of item in the singular, such as `machine`.
  - `format`: `lines` (each trimmed line is the value of the one placeholder), `table` (columns split by runs of spaces, or by `separator`, after `skip` header lines), `json` (the array at the JSON pointer `rows`, the root by default), or `subfolders` (the entries of the matched path at `depth`, 1 by default, without symlinks and without the names in `exclude`).
  - `list`: the `sh` command that prints the items, run in the home folder with a limit of 15 seconds. A pipeline with `awk`, `sed`, `grep`, or `cut` may reshape the output.
  - `remove`: the `sh` command that removes one item, with a `<placeholder>` for each value, such as `vagrant box remove --force --provider <provider> --box-version <version> <name>` or `mise uninstall <tool>@<version>`. Each value goes to the shell as one argument, never into the command text, and a job refuses a row that the list does not give at that moment. When the tool asks before it removes, the command has the documented flag that skips the question, because the confirmation of dclean replaces it.
  - `remove_all`: an optional `sh` command of the tool that removes every item of the kind at once, with no `<placeholder>`, such as `{engine} image prune --all --force`. The dialog offers it as "Remove all" after its own confirmation. Its official page is in a `# remove_all:` comment above it.
  - `fields`: for `table` and `json`, the source of each placeholder of `remove`: a 1-based column, or a JSON pointer such as `"/Name"`. `label`: an optional column or pointer that the dialog shows next to the values.
  - `{engine}`: in `list` and `remove` of a container engine rule, the CLI and its endpoint (`-H`) or connection (`--connection`) of the row, as separate arguments. A removal is refused when the engine changed since the cache list.
  - `subfolders` has no `list`, `remove`, `remove_all`, `fields`, or `label`: the chosen entry goes to the Trash.
  - `source`: the official page that documents the list and the removal, or the layout of the folder. A test fails when a built-in table has no https `source`.
- `command_only = true`: dclean cleans only with `clean_cmd` and never moves or deletes the folder by path. Without `clean_cmd`, the rule only reports the folder: the scan shows its path and size, its bytes stay out of the cleanable totals, and no cleanup is offered. Use it for persistent data, such as VM disks and installed toolchains.
- `min_age_days`: skip a candidate modified fewer than this many days ago (the newest mtime of the folder and of its marker). The default is 0.
- `min_size`: skip a candidate smaller than this many bytes. The default is 0.
- `enabled = false`: the rule ships switched off.
- `[rule.disposition]`: the check of the rule against the official documentation of its tool. `source` is the official page (or the source file of the official repository) that names the path or the marker, `platform` the platforms that it names the path for, `checked` the path or marker checked, and `clean` what a cleanup may do, checked apart from the detection. `manual` is the official page that documents `manual_cmd`. A rule that ships off has `off_reason`. A test fails when a built-in rule is off with no `off_reason`, or has a disposition and is on without `source`, `platform`, `checked`, and `clean`.

The rule `cachedir-tag` has no dirs and no paths. It matches a folder that holds a regular `CACHEDIR.TAG` file with the signature of https://bford.info/cachedir/ when no other rule matches the folder.

## Sources

Add or override rules in `~/.config/dclean/rules.d/*.toml` with the same format. A rule with the same id replaces the built-in one.

The project rules come from kondo (MIT, https://github.com/tbillington/kondo, `kondo-lib/src/lib.rs`). A new global rule ships with `enabled = false` and an `off_reason` until an official page confirms its paths; then it gets its disposition and is switched on.
