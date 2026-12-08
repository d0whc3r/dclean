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
| `packages` | list of folders | `[]` | Rule package folders, for example `["~/team/dclean-rules"]`. dclean reads them in this order, after the built-in rules and before `rules.d`. |
| `files` | list of files | `[]` | External rule files, for example `["~/team/zig.toml"]`. dclean reads them in this order, after the packages and before `rules.d`. |
| `approved` | list of rule ids | `[]` | The package and external rules that you switched on. Such a rule is off until its id is in this list. |

Rule files go in the `rules.d` folder next to `config.toml`. Read the [rule format](/dclean/reference/rules/).

### Rule packages

A rule package is a folder that a team shares, for example in a Git repository. It holds a `dclean-package.toml` file and `*.toml` rule files in the [rule format](/dclean/reference/rules/).

```toml
# dclean-package.toml
schema = 1
name = "team"
version = "1.2.0"
author = "Platform team"
```

- The Rules section shows a package rule with the origin `package` and the file `<name>@<version>/<file>`.
- Switch a package rule on in the Rules section or with `dclean rules enable <id>`. This adds its id to `approved`.
- A file in `rules.d` with the same id overrides the package rule.
- Remove the folder from `packages` to remove all its rules.
- A package holds data only, so dclean refuses a package rule with a `clean_cmd`.
- dclean also refuses a package rule with the id of a built-in rule or of a rule of an earlier package, a missing or malformed manifest, and a `schema` other than 1. The error names the package folder, and no rule loads until you fix it.

### External rule files

An external rule file is one `*.toml` file in the [rule format](/dclean/reference/rules/), for example a rule that a colleague exported. List it in `files`. It needs no manifest.

- The Rules section shows an external rule with the origin `external` and the path of its file.
- Switch an external rule on in the Rules section or with `dclean rules enable <id>`. This adds its id to `approved`.
- A file in `rules.d` with the same id overrides the external rule.
- Remove the file from `files` to remove its rules.
- An external rule holds data only, so dclean refuses one with a `clean_cmd`.
- dclean also refuses an external rule with the id of a built-in rule, of a package rule, or of a rule of an earlier file, and a file that it cannot read or parse. The error names the file, and no rule loads until you fix it.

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
packages = []
files = []
approved = []

[mcp]
enabled = false
allow_trash = false
gui_link = true
```

The source of this file is `crates/core/src/config.example.toml`.
