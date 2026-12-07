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
  scan    Scan a directory: show the biggest entries and the artifacts that can be cleaned
  caches  Show the size of the global tool caches that exist on this machine
  rules   List the enabled cleanup rules (built-in plus rules.d)
  mcp     Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config
  web     Serve the dclean UI on 127.0.0.1 and open it in the browser
  config  Show or create the configuration
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

### `dclean scan`

```text
Scan a directory: show the biggest entries and the artifacts that can be cleaned

Usage: dclean scan [OPTIONS] [PATH]

Arguments:
  [PATH]  Folder to scan. Defaults to the first of `scan.roots` in the config

Options:
  -t, --top <TOP>  Number of entries to show in each list [default: 15]
  -h, --help       Print help
```

### `dclean caches`

```text
Show the size of the global tool caches that exist on this machine

Usage: dclean caches

Options:
  -h, --help  Print help
```

### `dclean rules`

```text
List the enabled cleanup rules (built-in plus rules.d)

Usage: dclean rules

Options:
  -h, --help  Print help
```

### `dclean mcp`

```text
Run the MCP server on stdin and stdout. Needs `[mcp] enabled = true` in the config

Usage: dclean mcp

Options:
  -h, --help  Print help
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

### `dclean config`

```text
Show or create the configuration

Usage: dclean config <COMMAND>

Commands:
  path  Print the config directory
  init  Create config.toml with comments and an empty rules.d folder, if they do not exist
  show  Print the effective configuration
  help  Print this message or the help of the given subcommand(s)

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
