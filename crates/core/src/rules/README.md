# Built-in cleanup rules

Each `<ecosystem>.toml` file in this folder holds the built-in rules of one ecosystem, and each rule in it has that `ecosystem`. dclean loads the files in name order from the list in `crates/core/src/rules.rs`. A rule id must be unique across all the files. A duplicate fails the load and names both files.

## Rule fields

- A project rule: a directory named in `dirs` is an artifact when a sibling entry matches one of `markers` (an exact name or `*.ext`). No two project rules share both a dir and a marker, so the order of the files never changes which rule matches.
- A global rule: `paths` are cache folders or files. `~/` is the home folder. A path that does not exist on this machine is skipped, and a symlink is never a candidate. A `*`, `?`, or `[...]` in a path component matches the names of one folder level, for example `~/.gemini/tmp/*/checkpoints`, and a `**` component matches zero or more folder levels, for example `~/ide-data/vscode-*/**/CachedData`. A path cannot end in a bare `*` unless the rule sets `keep_newest`.
- `keep_newest`: for each path, the N newest matches by mtime are not candidates, for example the installed version of a tool next to its old versions. The default is 0.
- `safety`: `safe` is regenerated automatically, `caution` means a large download again or lost local state, and `dangerous` can lose data.
- `description`: optional text for what the other fields cannot say. The rule details show it after the text that dclean builds from the fields.
- `restore`: how the content comes back after a cleanup. The UI shows it.
- `clean_cmd`: the official clean command of the tool. A project rule runs it in the project folder (the parent of the artifact), and a global rule runs it in the home folder.
- `docs_url`: the official page of the tool that documents `clean_cmd`. Every built-in rule with a `clean_cmd` has one.
- `command_only = true`: dclean cleans only with `clean_cmd` and never moves or deletes the folder by path. Without `clean_cmd`, the rule only reports the folder: the scan shows its path and size, its bytes stay out of the cleanable totals, and no cleanup is offered. Use it for persistent data, such as VM disks and installed toolchains.
- `min_age_days`: skip a candidate modified fewer than this many days ago (the newest mtime of the folder and of its marker). The default is 0.
- `min_size`: skip a candidate smaller than this many bytes. The default is 0.
- `enabled = false`: the rule ships switched off.
- `[rule.disposition]`: the check of the rule against the official documentation of its tool. `source` is the official page (or the source file of the official repository) that names the path or the marker, `platform` the platforms that it names the path for, `checked` the path or marker checked, and `clean` what a cleanup may do, checked apart from the detection. A rule that ships off has `off_reason`. A test fails when a built-in rule is off with no `off_reason`, or has a disposition and is on without `source`, `platform`, `checked`, and `clean`.

The rule `cachedir-tag` has no dirs and no paths. It matches a folder that holds a regular `CACHEDIR.TAG` file with the signature of https://bford.info/cachedir/ when no other rule matches the folder.

## Sources

Add or override rules in `~/.config/dclean/rules.d/*.toml` with the same format. A rule with the same id replaces the built-in one.

The project rules come from kondo (MIT, https://github.com/tbillington/kondo, `kondo-lib/src/lib.rs`). A new global rule ships with `enabled = false` and an `off_reason` until an official page confirms its paths; then it gets its disposition and is switched on.
