---
title: Use the CLI
description: Scan folders, list tool caches and rules, and manage the config from the terminal.
sidebar:
  order: 1
---

The `dclean` CLI scans folders and shows what you can clean. It does not clean: use the [desktop app](/dclean/guides/desktop/) or the [web UI](/dclean/guides/web-ui/) for that. The [CLI reference](/dclean/reference/cli/) lists every option.

## Scan a folder

```sh
dclean scan ~/projects
```

Without a path, `dclean scan` scans the first folder of `scan.roots` in the config. Use `--top` to show more or fewer entries in each list:

```sh
dclean scan ~/projects --top 30
```

## List the tool caches

```sh
dclean caches
```

The output shows each global cache that exists on this machine, with its size, safety level, rule id, and path.

## List the rules

```sh
dclean rules
```

The output shows each enabled rule: the built-in rules and the rules in `rules.d`, without the rules that you switched off.

## Manage the config

```sh
dclean config path   # print the config folder
dclean config init   # write config.toml with comments and an empty rules.d
dclean config show   # print the effective config
```

Read the [config reference](/dclean/reference/config/).

## Start the other surfaces

- `dclean web` starts the [web UI](/dclean/guides/web-ui/).
- `dclean mcp` starts the [MCP server](/dclean/guides/mcp/).
