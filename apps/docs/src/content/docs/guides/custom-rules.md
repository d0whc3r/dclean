---
title: Add your own rules
description: Add, replace, or switch off cleanup rules with files in rules.d.
sidebar:
  order: 5
---

A rule file in `rules.d` adds a rule, replaces a built-in rule, or switches a rule off. The [rule format](/dclean/reference/rules/) lists every field.

## Add a rule

1. Find the config folder with `dclean config path`.
2. Run `dclean config init` if the folder has no `rules.d`.
3. Write a file such as `rules.d/bazel.toml`:

   ```toml
   [[rule]]
   id = "bazel"
   name = "Bazel"
   ecosystem = "jvm"
   safety = "safe"
   markers = ["MODULE.bazel", "WORKSPACE"]
   dirs = ["bazel-out"]
   restore = "The next bazel build writes it again."
   ```

4. Check that dclean reads it:

   ```sh
   dclean rules
   ```

dclean reads every `*.toml` file in `rules.d`, in name order.

## Replace a built-in rule

Give your rule the `id` of the built-in rule. The later rule replaces the earlier one. For example, this file adds `.svelte-kit` to the `node` rule:

```toml
[[rule]]
id = "node"
name = "Node.js"
ecosystem = "js"
safety = "safe"
markers = ["package.json"]
dirs = ["node_modules", ".next", ".svelte-kit"]
restore = "Your package manager installs it again from the lockfile."
```

## Switch a rule off

You can switch a rule off in two ways:

- Add its id to `[rules] disabled` in `config.toml`. The **Rules** tab of the UI does this for you.
- Set `enabled = false` in its rule file. The UI cannot switch this rule on. Edit the file to switch it on.

```toml
[rules]
disabled = ["python-venv"]
```

## Share rules with a team

A rule file is plain TOML. Keep your team's rules in a repository and copy or link the files into `rules.d`.
