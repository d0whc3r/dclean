---
title: Use the CLI
description: Scan folders, list tool caches and rules, and manage the config from the terminal.
sidebar:
  order: 1
---

The `dclean` CLI scans folders, shows what you can clean, and cleans it with `dclean clean`. It moves folders to the Trash by default. The [desktop app](/dclean/guides/desktop/) and the [web UI](/dclean/guides/web-ui/) do the same with a visual review. The [CLI reference](/dclean/reference/cli/) lists every option.

## Scan a folder

```sh
dclean scan ~/projects
```

Without a path, `dclean scan` scans [the start folder](/dclean/reference/config/#scan). Use `--top` to show more or fewer entries in each list:

```sh
dclean scan ~/projects --top 30
```

Use `--export` to also save the scan as a scan export (the Scan export section of the [App API](/dclean/reference/api/) page), a JSON file with the root, the time, the unreadable count, and the name, size, and modification time of every folder and file. The file holds the full paths, so share it with care. Open export in the Explorer of the app shows it read-only, with no cleanup action:

```sh
dclean scan ~/projects --export ~/scan.json
```

## Clean a folder

```sh
dclean clean ~/projects/web/node_modules
```

An enabled rule must match each path, and dclean refuses a symlink or a path that the config protects or ignores. The folder goes to the Trash by default. To delete it permanently, add `--method delete`; dclean then asks for confirmation, or you pass `--yes`. To run the official clean command of the rule instead, such as `cargo clean`, add `--command`.

To clean several paths at once, add `--jobs N` (1 to 4). Each path becomes a job, at most N run at the same time, and dclean prints each job when it ends. Ctrl-C cancels the queued jobs. A second Ctrl-C also stops the running clean commands.

## List the tool caches

```sh
dclean caches
```

The output shows each global cache that exists on this machine, with its size, safety level, rule id, and path. Each local container engine is a row too: each Docker context, such as Docker Desktop, OrbStack, Colima, or Rancher Desktop, and each Podman machine or the native Podman. Its path is `docker:<context>` or `podman:<connection>`, and its size is what the engine reports with `system df`, without the disk image of the VM. An engine that dclean cannot read shows its state, such as `stopped` or `remote`, in place of the size. The reclaimable space leaves out volumes, because they can hold user data. dclean never reads a context on another machine.

## List the rules

```sh
dclean rules
```

The output shows each rule, the built-in rules and the rules in `rules.d`, with its state and what the last scan found. To count what each rule finds on this machine, add `--scan PATH`. To switch a rule off or on:

```sh
dclean rules disable python-venv
dclean rules enable python-venv
```

## Manage the config

```sh
dclean config path   # print the config folder
dclean config init   # write config.toml with comments and an empty rules.d
dclean config show   # print the effective config
dclean config protect ~/projects/keep   # never propose this folder or anything inside it
dclean config ignore ~/projects/old/node_modules   # drop this one folder from the list
```

Read the [config reference](/dclean/reference/config/).

## Show the history and the free space

```sh
dclean history
dclean df ~/projects
dclean diff ~/projects
dclean alerts check ~/projects
```

`dclean history` lists the cleanups, and `dclean df` shows the total, used, and free space of the volume of a folder. `dclean diff` compares the last two scans of a folder: the scanned size, the cleanable bytes, and the ecosystems and projects that changed. When the rules or the protected and ignored folders changed between the two scans, it says so, because a change can then come from the rules. The Analysis section of the app shows the same comparison. `dclean alerts check` reports the `[[alerts]]` rules of the [config](/dclean/reference/config/) whose growth reached a threshold, each with a `Review:` command, and `dclean alerts list` prints the rules. An alert never cleans. Add `--json` to `scan`, `clean`, `caches`, `rules`, `history`, `df`, `diff`, `alerts`, `analysis`, `trash`, `apps`, `duplicates`, `worktrees`, `report`, and `schedule list` for output that a script can read. Each JSON document is an object with `schema_version` at the top level; a list is under a named key, such as `rules` or `history`. A new field keeps the version, and a removed or renamed field raises it. The JSON documents section of the [App API](/dclean/reference/api/) page describes the plan and the report of a cleanup. To call dclean from Raycast, Alfred, or a shell function, read [Use dclean from launchers and scripts](/dclean/guides/integrations/), which also lists the exit codes.

## Install shell completions and man pages

`dclean completions <shell>` prints the completion script for `bash`, `zsh`, `fish`, `elvish`, or `powershell`. Write it where your shell loads completions:

```sh
dclean completions bash > ~/.local/share/bash-completion/completions/dclean
dclean completions zsh > ~/.zfunc/_dclean   # with fpath=(~/.zfunc $fpath) in ~/.zshrc
dclean completions fish > ~/.config/fish/completions/dclean.fish
```

`dclean man <folder>` writes the man pages into the folder: `dclean.1` and one page for each subcommand, such as `dclean-scan.1`.

```sh
dclean man ~/.local/share/man/man1
man dclean
```

The help of `dclean` does not list these two commands, because they are for setup only.

## Start the other surfaces

- `dclean web` starts the [web UI](/dclean/guides/web-ui/).
- `dclean mcp` starts the [MCP server](/dclean/guides/mcp/).
