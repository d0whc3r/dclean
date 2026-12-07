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
