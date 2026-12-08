---
title: config.toml
description: Every key of the dclean config file, with its default.
sidebar:
  order: 2
---

`config.toml` is in `$XDG_CONFIG_HOME/dclean`, or `~/.config/dclean` on macOS and Linux. Every key is optional. A missing file gives the defaults. dclean refuses an unknown key.

`dclean config init` writes this file with comments. `dclean config show` prints the effective config. In a path, `~/` is your home folder.

## Top-level keys

| Key         | Type          | Default | Effect                                                   |
| ----------- | ------------- | ------- | -------------------------------------------------------- |
| `protected` | list of paths | `[]`    | dclean never proposes these folders or anything in them. |
| `ignored`   | list of paths | `[]`    | dclean never proposes these single folders.              |

## `[scan]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `roots` | list of paths | `[]` | The folders to scan when you do not name one. The CLI and the app use the first one. |

Without a folder in the command and without `roots`, dclean picks the start folder in this order:

1. The folder where dclean runs, unless it is `/` or your home folder. The desktop app opened from the Dock or a launcher runs in one of those two.
2. The first of these folders in your home folder that exists: `projects`, `Projects`, `code`, `Code`, `dev`, `Developer`, `src`, `workspace`, `repos`, `git`, `github`.
3. Your home folder.

## `[rules]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `disabled` | list of rule ids | `[]` | The rules to switch off, for example `["python-venv"]`. |

Rule files go in the `rules.d` folder next to `config.toml`. Read the [rule format](/dclean/reference/rules/).

## `[mcp]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `enabled` | boolean | `false` | Lets `dclean mcp` start. |
| `allow_trash` | boolean | `false` | Lets an AI client move candidates to the Trash. It can never delete permanently. |
| `gui_link` | boolean | `true` | Lets an AI client see and drive the open desktop app or web UI. |

## The default file

```toml
# Every key is optional; the values below are the defaults.

protected = []
ignored = []

[scan]
roots = []

[rules]
disabled = []

[mcp]
enabled = false
allow_trash = false
gui_link = true
```

The source of this file is `crates/core/src/config.example.toml`.
